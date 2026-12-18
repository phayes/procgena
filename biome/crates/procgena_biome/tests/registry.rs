//! Ecotope recipes read through a recipe library, so a project's Ecotope
//! can use the project's flora, plants, stones, dead wood and mushrooms.

use procgena_biome::{AssetOptions, Ecotope, EcotopeRecipe};
use procgena_core::ChildKey;
use procgena_core::library::{Layer, Library, link_parts, restore_references};
use procgena_core::recipe::{Document, RecipeFileError, to_value};
use procgena_flora::FloraRecipe;
use procgena_stone::StoneRecipe;
use serde_json::Value;

mod support;

use support::library;

#[test]
fn register_adds_every_kind_an_ecotope_or_biome_names() {
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    let kinds: Vec<&str> = library.kinds().collect();
    assert_eq!(
        kinds,
        [
            "terrain", "ecotope", "flora", "plant", "stone", "deadwood", "mushroom"
        ]
    );
}

#[test]
fn register_keeps_the_kinds_already_there() {
    let mut library = Library::new();
    library.register::<StoneRecipe>().register::<FloraRecipe>();
    procgena_biome::register(&mut library);
    procgena_biome::register(&mut library);
    let kinds: Vec<&str> = library.kinds().collect();
    assert_eq!(
        kinds,
        [
            "stone", "flora", "terrain", "ecotope", "plant", "deadwood", "mushroom"
        ]
    );
}

#[test]
fn a_built_in_ecotope_reads_the_same_through_a_library() {
    let library = library();
    for builtin in EcotopeRecipe::all() {
        let text = std::fs::read_to_string(
            procgena_core::library::assets_dir()
                .join("recipes/ecotope")
                .join(format!("{}.ecotope.yml", builtin.key)),
        )
        .unwrap();
        let read: EcotopeRecipe = library.read(&builtin.key, &text).unwrap();

        // The library links the entries' references: they save as the code
        // recipe's do...
        let restored = |ecotope| {
            let mut value = to_value(ecotope);
            restore_references(&mut value);
            value
        };
        assert_eq!(
            restored(&read.ecotope),
            restored(&builtin.ecotope),
            "{}",
            builtin.key
        );

        // ...and build the same assets in the same places.
        let entries = |ecotope: &Ecotope| {
            ecotope
                .layers
                .values()
                .flat_map(|layer| layer.entries.values())
                .map(|entry| (entry.asset.options().clone(), entry.placement.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            entries(&read.ecotope),
            entries(&builtin.ecotope),
            "{}",
            builtin.key
        );
    }
}

#[test]
fn coastal_forest_resolves_a_project_fir() {
    let mut library = library();
    library
        .add(
            "flora",
            "short_fir",
            "base: tg_douglas_fir\nflora:\n  recipe: {height: 12.5}\n",
            None,
        )
        .unwrap();
    library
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
    let forest = library.resolve::<EcotopeRecipe>("young_forest").unwrap();
    let canopy = &forest.ecotope.layers[&ChildKey::from_static("canopy")];
    let firs = &canopy.entries[&ChildKey::from_static("firs")];
    let AssetOptions::Flora(fir) = firs.asset.options() else {
        panic!("expected flora");
    };
    assert_eq!(fir.recipe.species, "Douglas Fir");
    assert_eq!(fir.recipe.height, 12.5);
    assert_eq!(firs.placement.spacing, 4.);
    let uses = library.used_by("flora", Layer::Project, "short_fir");
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].key, "young_forest");
    assert_eq!(
        uses[0].path.as_deref(),
        Some("layers.canopy.entries.firs.flora")
    );
}

#[test]
fn a_project_ecotope_uses_project_assets() {
    let mut library = library();
    library
        .add(
            "flora",
            "tall_pine",
            "base: tg_scots_pine\nflora:\n  recipe: {height: 18.0}\n",
            None,
        )
        .unwrap();
    library
        .add("flora", "taller_pine", "base: tall_pine\n", None)
        .unwrap();
    library
        .add("stone", "my_boulder", "base: lichen_boulder\n", None)
        .unwrap();
    library
        .add(
            "ecotope",
            "dark_forest",
            "base: pine_forest_floor
ecotope:
  layers:
    pines:
      entries:
        pine_small: { flora: taller_pine, density: 0.05 }
    boulders:
      entries:
        boulders: { stone: my_boulder }
",
            None,
        )
        .unwrap();

    let forest = library.resolve::<EcotopeRecipe>("dark_forest").unwrap();
    let taller = library.resolve::<FloraRecipe>("taller_pine").unwrap();

    let pines = &forest.ecotope.layers[&ChildKey::from_static("pines")];
    let pine = &pines.entries[&ChildKey::from_static("pine_small")];
    assert_eq!(pine.placement.density, 0.05);
    assert_eq!(
        pine.asset.options(),
        &AssetOptions::Flora(taller.flora.clone())
    );
    assert_eq!(pines.entries.len(), 3);
    let boulders = &forest.ecotope.layers[&ChildKey::from_static("boulders")];
    let rock = &boulders.entries[&ChildKey::from_static("boulders")];
    assert_eq!(
        rock.asset.options(),
        &AssetOptions::Stone(
            library
                .resolve::<StoneRecipe>("builtin:lichen_boulder")
                .unwrap()
                .stone
                .clone()
        )
    );
    assert_eq!(rock.placement.spacing, 5.);
    // Everything else comes from the base.
    let base = support::builtin_ecotope("pine_forest_floor");
    assert_eq!(forest.ecotope.layers.len(), base.ecotope.layers.len());

    // "Used by" finds the Ecotope from each asset.
    let uses = library.used_by("flora", Layer::Project, "taller_pine");
    let paths: Vec<_> = uses
        .iter()
        .map(|used| (used.key.as_str(), used.path.as_deref()))
        .collect();
    assert_eq!(
        paths,
        [("dark_forest", Some("layers.pines.entries.pine_small.flora"))]
    );
    let uses = library.used_by("stone", Layer::Project, "my_boulder");
    assert_eq!(
        uses[0].path.as_deref(),
        Some("layers.boulders.entries.boulders.stone")
    );
}

#[test]
fn an_unknown_asset_names_its_setting() {
    let mut library = library();
    library
        .add(
            "ecotope",
            "bad",
            "base: pine_forest_floor\necotope:\n  layers:\n    logs:\n      entries:\n        wood: { deadwood: nope }\n",
            None,
        )
        .unwrap();
    let error = library.resolve::<EcotopeRecipe>("bad").unwrap_err();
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
    let mut r = library();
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
    let land = biome.terrain_options(72);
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

/// The reference a link at `path` in `value` holds.
fn reference_at<'a>(value: &'a Value, path: &str) -> &'a Value {
    let slot = path.split('.').fold(value, |value, key| &value[key]);
    link_parts(slot)
        .unwrap_or_else(|| panic!("no link at {path}: {slot}"))
        .0
}

#[test]
fn a_biome_links_its_ecotopes_and_their_entries_at_every_level() {
    let mut library = library();
    library
        .add(
            "stone",
            "my_boulder",
            "base: boulder\nstone:\n  scale: 1.5\n",
            None,
        )
        .unwrap();
    library
        .add(
            "ecotope",
            "my_floor",
            "ecotope:
  layers:
    stones:
      priority: 900
      algorithm: points
      entries:
        own: { stone: my_boulder, density: 0.05, spacing: 2.0 }
",
            None,
        )
        .unwrap();
    library
        .add(
            "biome",
            "my_biome",
            "biome:
  terrain: rolling_hills
  ecotopes:
    floor: { ecotope: my_floor }
    rocks:
      ecotope:
        base: boulder_field
        layers:
          extra:
            priority: 1
            algorithm: points
            entries:
              mine: { stone: my_boulder, density: 0.01 }
",
            None,
        )
        .unwrap();

    // Every reference is a link, down to the entries of a linked Ecotope
    // and of an Ecotope based on a built-in one.
    let biome = library
        .resolve::<procgena_biome::BiomeFile>("my_biome")
        .unwrap();
    let value = to_value(&biome.options);
    assert_eq!(reference_at(&value, "terrain"), "rolling_hills");
    assert_eq!(reference_at(&value, "ecotopes.floor.ecotope"), "my_floor");
    let own = "ecotopes.floor.ecotope.$resolved.layers.stones.entries.own.stone";
    assert_eq!(reference_at(&value, own), "my_boulder");
    let mine = "ecotopes.rocks.ecotope.$resolved.layers.extra.entries.mine.stone";
    assert_eq!(reference_at(&value, mine), "my_boulder");
    let builtin = "ecotopes.rocks.ecotope.$resolved.layers.boulders.entries.boulders.stone";
    assert_eq!(reference_at(&value, builtin), "builtin:boulder");

    // They build what they name.
    let resolved = biome.options.resolve().unwrap();
    let scale = |rule: usize, layer: &str, entry: &str| {
        let ecotope = &resolved.ecotope_rules[rule].ecotope;
        let entry =
            &ecotope.layers[&ChildKey::new(layer).unwrap()].entries[&ChildKey::new(entry).unwrap()];
        let AssetOptions::Stone(stone) = entry.asset.options() else {
            panic!("expected a stone");
        };
        stone.scale
    };
    assert_eq!(scale(0, "stones", "own"), 1.5);
    assert_eq!(scale(1, "extra", "mine"), 1.5);

    // The saved settings hold the references.
    let settings = library.settings("biome", "my_biome").unwrap();
    assert!(!settings.to_string().contains('$'), "{settings}");
    assert_eq!(settings["ecotopes"]["floor"]["ecotope"], "my_floor");

    // Changing the stone changes the Biome that uses it through its
    // Ecotope, and "used by" finds both users.
    library
        .add(
            "stone",
            "my_boulder",
            "base: boulder\nstone:\n  scale: 3.0\n",
            None,
        )
        .unwrap();
    let biome = library
        .resolve::<procgena_biome::BiomeFile>("my_biome")
        .unwrap();
    let value = to_value(&biome.options);
    let own_settings = own.split('.').fold(&value, |value, key| &value[key]);
    assert_eq!(link_parts(own_settings).unwrap().1["scale"], 3.0);
    let users: Vec<(String, Option<String>)> = library
        .used_by("stone", Layer::Project, "my_boulder")
        .into_iter()
        .map(|used| (used.key, used.path))
        .collect();
    assert_eq!(
        users,
        [
            (
                "my_floor".to_owned(),
                Some("layers.stones.entries.own.stone".to_owned())
            ),
            (
                "my_biome".to_owned(),
                Some("ecotopes.rocks.ecotope.layers.extra.entries.mine.stone".to_owned())
            ),
        ]
    );
}

#[test]
fn a_file_based_on_a_thin_treegen_file_saves_only_its_changes() {
    let mut library = library();
    library
        .add(
            "flora",
            "thin_oak",
            "flora:\n  recipe:\n    species: English Oak\n    height: 12\n",
            None,
        )
        .unwrap();
    library
        .add(
            "flora",
            "my_thin_oak",
            "base: thin_oak\nflora:\n  recipe:\n    lean: 0.1\n",
            None,
        )
        .unwrap();

    // The full settings are every setting the species fills in.
    let settings = library.settings("flora", "my_thin_oak").unwrap();
    assert_eq!(settings["recipe"]["height"], 12.0);
    assert_eq!(settings["recipe"]["lean"], 0.1);
    assert_eq!(settings["recipe"]["branches"], 21);

    // Saved over its base, it holds only what its author changed.
    let document = Document {
        base: Some("thin_oak".to_owned()),
        settings: Some(settings),
        ..Document::default()
    };
    let text = library
        .file_text("flora", "my_thin_oak", &document)
        .unwrap();
    assert_eq!(text, "base: thin_oak\nflora:\n  recipe:\n    lean: 0.1\n");
}

#[test]
fn built_in_biomes_are_listed_in_the_catalogue_order() {
    use procgena_biome::BiomeRecipe;
    let keys = |biomes: &[BiomeRecipe]| -> Vec<String> {
        biomes.iter().map(|recipe| recipe.key.to_string()).collect()
    };
    let today: Vec<String> = BiomeRecipe::all()
        .map(|recipe| recipe.key.to_string())
        .collect();
    let mut library = library();
    let built_in = BiomeRecipe::built_in(&library).unwrap();
    assert_eq!(keys(&built_in), today);
    let terrain = |recipe: &BiomeRecipe| recipe.biome.terrain_options(0);
    for (read, code) in built_in.iter().zip(BiomeRecipe::all()) {
        assert_eq!(read.name, code.name);
        assert_eq!(terrain(read), terrain(code), "{}", read.key);
        assert_eq!(
            read.biome.ecotope_rules.len(),
            code.biome.ecotope_rules.len()
        );
    }

    // A project Biome with a built-in's key is not listed, and doesn't
    // replace the built-in.
    library
        .add("biome", "plains", "biome:\n  terrain: mountains\n", None)
        .unwrap();
    let with_project = BiomeRecipe::built_in(&library).unwrap();
    assert_eq!(with_project, built_in);

    // A library without the Biome kind is an error.
    let mut bare = Library::new();
    procgena_biome::register(&mut bare);
    assert_eq!(
        BiomeRecipe::built_in(&bare),
        Err(procgena_biome::BuiltInBiomesError::NoBiomeKind(
            RecipeFileError::UnknownKind {
                kind: "biome".to_owned()
            }
        ))
    );
}

#[test]
fn a_built_in_biome_that_cant_be_read_is_an_error_naming_it() {
    use procgena_biome::{BiomeRecipe, BuiltInBiomesError};
    use procgena_core::library::recipe_path;

    // An assets folder whose only Biome names an Ecotope there is none of.
    let assets = std::env::temp_dir().join(format!("procgena-biome-broken-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&assets);
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::write(assets.join("procgena.yml"), "format: 1\nid: builtin\n").unwrap();
    let path = recipe_path(&assets.join("recipes"), "biome", "marsh");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        "biome:\n  terrain: plains\n  ecotopes:\n    reeds: { ecotope: nowhere }\n",
    )
    .unwrap();

    // The terrain it names is there, so the missing Ecotope is the problem.
    let recipes = procgena_core::library::assets_dir().join("recipes");
    let plains = recipe_path(&assets.join("recipes"), "terrain", "plains");
    std::fs::create_dir_all(plains.parent().unwrap()).unwrap();
    std::fs::copy(recipe_path(&recipes, "terrain", "plains"), plains).unwrap();
    let mut library = library();
    library.load_assets(&assets).unwrap();

    let error = BiomeRecipe::built_in(&library).unwrap_err();
    let BuiltInBiomesError::Biome { key, error: cause } = &error else {
        panic!("expected the Biome's error, got {error:?}");
    };
    assert_eq!(key, "marsh");
    assert!(cause.to_string().contains("nowhere"), "{cause}");
    assert!(error.to_string().contains("marsh"), "{error}");
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn built_in_biomes_read_from_files_keep_the_catalogue_order() {
    use procgena_biome::BiomeRecipe;
    use procgena_core::library::recipe_path;
    use procgena_core::recipe::Recipe;

    // Every built-in Biome written to an assets folder, as its file would be.
    let code = library();
    let assets = std::env::temp_dir().join(format!("procgena-biome-assets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&assets);
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::write(assets.join("procgena.yml"), "format: 1\nid: builtin\n").unwrap();

    // The other kinds' built-in files, which the Biomes' Ecotopes name.
    let built_ins = procgena_core::library::assets_dir().join("recipes");
    for kind in std::fs::read_dir(&built_ins).unwrap() {
        let kind = kind.unwrap().path();
        let copy = assets.join("recipes").join(kind.file_name().unwrap());
        std::fs::create_dir_all(&copy).unwrap();
        for file in std::fs::read_dir(&kind).unwrap() {
            let file = file.unwrap().path();
            std::fs::copy(&file, copy.join(file.file_name().unwrap())).unwrap();
        }
    }

    for file in procgena_biome::BiomeFile::all() {
        let document = Document {
            name: Some(file.name().to_owned()),
            description: Some(file.description().to_owned()),
            group: Some(file.group().to_owned()),
            settings: Some(
                code.settings("biome", &format!("builtin:{}", file.key()))
                    .unwrap(),
            ),
            ..Document::default()
        };
        let text = code.file_text("biome", file.key(), &document).unwrap();
        let path = recipe_path(&assets.join("recipes"), "biome", file.key());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    let mut library = library();
    library.load_assets(&assets).unwrap();
    assert!(library.problems().is_empty(), "{:?}", library.problems());
    assert_eq!(
        BiomeRecipe::built_in(&library).unwrap(),
        BiomeRecipe::built_in(&code).unwrap()
    );
    std::fs::remove_dir_all(&assets).unwrap();
}
