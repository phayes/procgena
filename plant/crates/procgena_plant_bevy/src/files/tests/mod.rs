use bevy::MinimalPlugins;
use bevy::asset::{AssetPlugin, AssetServer, Assets, Handle};

use super::*;
use crate::tests::{covers, library, plant_recipes};

/// An app that loads plant and cover files, with `library` inserted after
/// the plugins if given.
fn app(library: Option<Library>) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<PlantRecipeAsset>()
        .init_asset::<CoverAsset>()
        .add_plugins(PlantFilePlugin);
    if let Some(library) = library {
        app.insert_resource(AssetLibrary::new(library));
    }
    app
}

/// Runs `app` until every one of `handles` has loaded, or a second has
/// passed.
fn load<A: Asset>(app: &mut App, handles: &[Handle<A>]) {
    for _ in 0..500 {
        app.update();
        let assets = app.world().resource::<Assets<A>>();
        if handles.iter().all(|handle| assets.get(handle).is_some()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn every_recipe_is_shipped_as_an_embedded_file_that_is_the_recipe() {
    let mut app = app(None);
    let recipes = covers();
    let plant_recipes = plant_recipes();
    let (plants, covers): (Vec<Handle<PlantRecipeAsset>>, Vec<Handle<CoverAsset>>) = {
        let server = app.world().resource::<AssetServer>();
        let plants = plant_recipes
            .iter()
            .map(|recipe| {
                server.load(format!(
                    "embedded://procgena_plant/plants/{}.plant.yml",
                    recipe.key
                ))
            })
            .collect();
        let covers = recipes
            .iter()
            .map(|recipe| {
                server.load(format!(
                    "embedded://procgena_plant/ecotopes/{}.ecotope.yml",
                    recipe.key
                ))
            })
            .collect();
        (plants, covers)
    };
    load(&mut app, &plants);
    load(&mut app, &covers);

    // A loaded file's key is its file name, and it keeps its group.
    let plant_assets = app.world().resource::<Assets<PlantRecipeAsset>>();
    for (recipe, handle) in plant_recipes.iter().zip(&plants) {
        let loaded = plant_assets
            .get(handle)
            .unwrap_or_else(|| panic!("{} did not load", recipe.key));
        assert_eq!(loaded.0, **recipe, "{}", recipe.key);
    }
    let cover_assets = app.world().resource::<Assets<CoverAsset>>();
    for (recipe, handle) in recipes.iter().zip(&covers) {
        let loaded = cover_assets
            .get(handle)
            .unwrap_or_else(|| panic!("{} did not load", recipe.key));
        assert_eq!(&loaded.0, recipe, "{}", recipe.key);
    }
}

#[test]
fn the_embedded_ecotopes_are_the_built_in_covers() {
    let mut embedded: Vec<String> = builtin_files(library())
        .into_iter()
        .filter_map(|(path, _)| {
            Some(
                path.strip_prefix("procgena_plant/ecotopes/")?
                    .strip_suffix(".ecotope.yml")?
                    .to_owned(),
            )
        })
        .collect();
    let mut covers: Vec<String> = covers()
        .into_iter()
        .map(|cover| cover.key.into_owned())
        .collect();
    embedded.sort();
    covers.sort();
    assert_eq!(embedded, covers);
}

#[test]
fn a_file_names_the_apps_own_plants_and_a_built_in_file_the_built_in_ones() {
    // The app's library, inserted after the plugins, has its own
    // `meadow_grass`, and a cover file and a plant file both name it.
    let mut library = library().clone();
    library
        .add(
            PlantRecipe::KIND,
            "meadow_grass",
            "base: meadow_grass\nplant:\n  width: 0.031\n",
            None,
        )
        .unwrap();
    let mut app = app(Some(library));
    // Loaders see the app's own library from its first frame on.
    app.update();
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    let files: [(&str, &str); 2] = [
        (
            "test/my_meadow.ecotope.yml",
            "ecotope:
  layers:
    grass:
      priority: 1
      algorithm: cover
      entries:
        a: {plant: meadow_grass, density: 10.0}
",
        ),
        (
            "test/my_grass.plant.yml",
            "base: meadow_grass\nplant:\n  height: [0.2, 0.4]\n",
        ),
    ];
    for (path, text) in files {
        registry.insert_asset(PathBuf::new(), Path::new(path), text.as_bytes().to_vec());
    }
    let server = app.world().resource::<AssetServer>();
    let cover: Handle<CoverAsset> = server.load("embedded://test/my_meadow.ecotope.yml");
    let plant: Handle<PlantRecipeAsset> = server.load("embedded://test/my_grass.plant.yml");
    let builtin: Handle<CoverAsset> =
        server.load("embedded://procgena_plant/ecotopes/meadow.ecotope.yml");
    load(&mut app, &[cover.clone(), builtin.clone()]);
    load(&mut app, std::slice::from_ref(&plant));

    let covers = app.world().resource::<Assets<CoverAsset>>();
    let cover = &covers.get(&cover).expect("the cover loaded").0;
    assert_eq!(cover.key, "my_meadow");
    assert_eq!(cover.buffer.plants[0].plant.width, 0.031);
    // The built-in files name the built-in plants, whatever the app has.
    let builtin = &covers.get(&builtin).expect("the built-in cover loaded").0;
    assert_eq!(builtin, &crate::tests::cover("meadow"));
    let plants = app.world().resource::<Assets<PlantRecipeAsset>>();
    let plant = &plants.get(&plant).expect("the plant loaded").0;
    assert_eq!(plant.key, "my_grass");
    assert_eq!(plant.plant.width, 0.031);
}
