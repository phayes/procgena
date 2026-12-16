//! Ecotope recipes read through a recipe registry, so a project's Ecotope
//! can use the project's flora, trees, plants, stones, dead wood and mushrooms.

use procgena_biome::{AssetOptions, EcotopeRecipe};
use procgena_core::ChildKey;
use procgena_core::recipe::{Layer, RecipeFileError, Registry};
use procgena_deadwood::DeadwoodRecipe;
use procgena_flora::FloraRecipe;
use procgena_mushroom::MushroomRecipe;
use procgena_plant::PlantRecipe;
use procgena_stone::StoneRecipe;
use procgena_tree::TreeRecipe;

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry
        .register::<TreeRecipe>()
        .register::<FloraRecipe>()
        .register::<PlantRecipe>()
        .register::<StoneRecipe>()
        .register::<DeadwoodRecipe>()
        .register::<MushroomRecipe>()
        .register::<EcotopeRecipe>();
    registry
}

#[test]
fn a_built_in_ecotope_reads_the_same_through_a_registry() {
    let registry = registry();
    for builtin in EcotopeRecipe::all() {
        let text = std::fs::read_to_string(format!(
            "{}/ecotopes/{}.ecotope.yml",
            env!("CARGO_MANIFEST_DIR"),
            builtin.key
        ))
        .unwrap();
        let read: EcotopeRecipe = registry.read(&builtin.key, &text).unwrap();
        assert_eq!(read.ecotope, builtin.ecotope, "{}", builtin.key);
    }
}

#[test]
fn coastal_forest_resolves_a_project_fir() {
    let mut registry = registry();
    registry
        .add(
            "flora",
            "short_fir",
            "base: tg_douglas_fir\nflora:\n  recipe: {height: 12.5}\n",
            None,
        )
        .unwrap();
    registry
        .add(
            "ecotope",
            "young_forest",
            "base: tg_coastal_forest
ecotope:
  layers:
    canopy:
      entries:
        firs: {flora: short_fir}
",
            None,
        )
        .unwrap();
    let forest = registry.resolve::<EcotopeRecipe>("young_forest").unwrap();
    let canopy = &forest.ecotope.layers[&ChildKey::from_static("canopy")];
    let firs = &canopy.entries[&ChildKey::from_static("firs")];
    let AssetOptions::Flora(fir) = firs.asset.options() else {
        panic!("expected flora");
    };
    assert_eq!(fir.recipe.species, "Douglas Fir");
    assert_eq!(fir.recipe.height, 12.5);
    assert_eq!(firs.placement.spacing, 4.);
    let uses = registry.used_by("flora", Layer::Project, "short_fir");
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].key, "young_forest");
    assert_eq!(
        uses[0].path.as_deref(),
        Some("layers.canopy.entries.firs.flora")
    );
}

#[test]
fn a_project_ecotope_uses_project_assets() {
    let mut registry = registry();
    registry
        .add(
            "tree",
            "tall_pine",
            "base: pine_medium\ntree:\n  default_seed: 77\n",
            None,
        )
        .unwrap();
    registry
        .add("tree", "taller_pine", "base: tall_pine\n", None)
        .unwrap();
    registry
        .add("stone", "my_boulder", "base: lichen_boulder\n", None)
        .unwrap();
    registry
        .add(
            "ecotope",
            "dark_forest",
            "base: pine_forest_floor
ecotope:
  layers:
    pines:
      entries:
        pine_small: { tree: taller_pine, density: 0.05 }
    boulders:
      entries:
        boulders: { stone: my_boulder }
",
            None,
        )
        .unwrap();

    let forest = registry.resolve::<EcotopeRecipe>("dark_forest").unwrap();
    let taller = registry.resolve::<TreeRecipe>("taller_pine").unwrap();

    let pines = &forest.ecotope.layers[&ChildKey::from_static("pines")];
    let pine = &pines.entries[&ChildKey::from_static("pine_small")];
    assert_eq!(pine.placement.density, 0.05);
    assert_eq!(
        pine.asset.options(),
        &AssetOptions::Tree(taller.tree.clone())
    );
    assert_eq!(pines.entries.len(), 3);
    let boulders = &forest.ecotope.layers[&ChildKey::from_static("boulders")];
    let rock = &boulders.entries[&ChildKey::from_static("boulders")];
    assert_eq!(
        rock.asset.options(),
        &AssetOptions::Stone(StoneRecipe::lichen_boulder().stone.clone())
    );
    assert_eq!(rock.placement.spacing, 5.);
    // Everything else comes from the base.
    let base = EcotopeRecipe::pine_forest_floor();
    assert_eq!(forest.ecotope.layers.len(), base.ecotope.layers.len());

    // "Used by" finds the Ecotope from each asset.
    let uses = registry.used_by("tree", Layer::Project, "taller_pine");
    let paths: Vec<_> = uses
        .iter()
        .map(|used| (used.key.as_str(), used.path.as_deref()))
        .collect();
    assert_eq!(
        paths,
        [("dark_forest", Some("layers.pines.entries.pine_small.tree"))]
    );
    let uses = registry.used_by("stone", Layer::Project, "my_boulder");
    assert_eq!(
        uses[0].path.as_deref(),
        Some("layers.boulders.entries.boulders.stone")
    );
}

#[test]
fn an_unknown_asset_names_its_setting() {
    let mut registry = registry();
    registry
        .add(
            "ecotope",
            "bad",
            "base: pine_forest_floor\necotope:\n  layers:\n    logs:\n      entries:\n        wood: { deadwood: nope }\n",
            None,
        )
        .unwrap();
    let error = registry.resolve::<EcotopeRecipe>("bad").unwrap_err();
    let RecipeFileError::Setting { path, message } = error else {
        panic!("expected a setting error, got {error:?}");
    };
    assert_eq!(path, "ecotope.layers.logs.entries.wood.deadwood");
    assert!(
        message.contains("unknown deadwood recipe \"nope\""),
        "{message}"
    );
}

#[test]
fn project_terrain_and_ecotope_resolve_together() {
    use procgena_biome::BiomeFile;
    use procgena_terrain::TerrainRecipe;
    let mut r = registry();
    r.register::<TerrainRecipe>().register::<BiomeFile>();
    r.add(
        "terrain",
        "bluffs",
        "base: rolling_hills\nterrain:\n  base: { elevation: 81 }\n",
        None,
    )
    .unwrap();
    r.add(
        "ecotope",
        "mixed",
        "base: meadow\necotope:\n  layers:\n    foliage: { priority: 846 }\n",
        None,
    )
    .unwrap();
    r.add(
        "biome",
        "local",
        "biome:
  terrain: bluffs
  ecotopes:
    edge: { ecotope: mixed, landforms: [slope] }
",
        None,
    )
    .unwrap();
    let file = r.resolve::<BiomeFile>("local").unwrap();
    for (kind, key, path) in [
        ("ecotope", "mixed", "ecotopes.edge.ecotope"),
        ("terrain", "bluffs", "terrain"),
    ] {
        let uses = r.used_by(kind, Layer::Project, key);
        assert!(
            uses.iter()
                .any(|u| u.key == "local" && u.path.as_deref() == Some(path))
        );
    }
    let biome = file.options.resolve().unwrap();
    let land = biome.terrain_options(72).unwrap();
    assert_eq!(land.default_seed, 72);
    assert_eq!(land.base.elevation, 81.);
    assert_eq!(
        biome.ecotope_rules[0]
            .ecotope
            .layers
            .values()
            .next()
            .unwrap()
            .priority,
        846
    );
}
