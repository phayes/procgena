//! A World of empty Biomes: Biomes follow the fields and pins, seeds are
//! stable, and each region's land takes its Biome's settings.

mod common;

use std::borrow::Cow;

use glam::{DVec2, IVec2};
use procgena_biome::BiomeRecipe;
use procgena_core::world_seed;
use procgena_terrain::{
    ElevationOptions, NoiseLayer, RegionId, RegionKey, TerrainGenerator, fixtures,
};
use procgena_world::{
    BiomePin, BiomeRule, BiomeRules, FieldRange, World, WorldError, WorldOptions,
    WorldOptionsError, WorldRecipe, WorldScale,
};

/// The regions whose sites are in the `n` × `n` lattice cells around the
/// origin.
fn regions(n: i32) -> Vec<RegionId> {
    let half = n / 2;
    (-half..n - half)
        .flat_map(|x| (-half..n - half).map(move |z| RegionKey(IVec2::new(x, z)).id()))
        .collect()
}

/// A noise layer that adds nothing.
fn off(layer: &NoiseLayer) -> NoiseLayer {
    NoiseLayer {
        height: 0.0,
        ..layer.clone()
    }
}

/// E as a plain tilt: `slope` metres of rise per metre along x.
fn tilted(slope: f64) -> ElevationOptions {
    let e = ElevationOptions::default();
    ElevationOptions {
        continents: off(&e.continents),
        uplift: off(&e.uplift),
        tilt: DVec2::new(slope, 0.0),
        ..e
    }
}

/// A rule giving `biome` wherever all three bounds hold.
fn rule(
    biome: &str,
    elevation: FieldRange,
    ruggedness: FieldRange,
    moisture: FieldRange,
) -> BiomeRule {
    BiomeRule {
        biome: biome.to_owned(),
        elevation,
        ruggedness,
        moisture,
    }
}

/// Plains everywhere, unless pinned.
fn all_plains() -> BiomeRules {
    BiomeRules {
        rules: Vec::new(),
        fallback: "plains".to_owned(),
    }
}

/// A neighbour of `region`: the region across the first side of its border.
fn neighbour(world: &World, region: RegionId) -> RegionId {
    let sides = world.terrain().outline(region, 100.0).expect("in range");
    sides[0].neighbour.id()
}

#[test]
fn biomes_follow_e() {
    // E rises to the east; mountains wherever it is above sea level.
    let options = WorldOptions {
        elevation: tilted(0.01),
        biomes: BiomeRules {
            rules: vec![rule(
                "mountains",
                FieldRange::at_least(0.0),
                FieldRange::ANY,
                FieldRange::ANY,
            )],
            fallback: "plains".to_owned(),
        },
        ..WorldOptions::default()
    };
    let world = common::world(options).expect("valid World");
    let (mut east, mut west) = (0, 0);
    for region in regions(12) {
        let site = world.terrain().site(region);
        let biome = world.biome(region);
        let expected = if site.x >= 0.0 { "mountains" } else { "plains" };
        assert_eq!(biome.recipe.key, expected, "region at {site}");
        assert!(!biome.pinned);
        assert_eq!(biome.fields, world.fields(site));
        if site.x >= 0.0 {
            east += 1;
        } else {
            west += 1;
        }
    }
    assert!(east > 20 && west > 20, "{east} east, {west} west");
}

#[test]
fn biomes_follow_the_selector_fields() {
    let options = WorldOptions {
        biomes: BiomeRules {
            rules: vec![
                rule(
                    "mountains",
                    FieldRange::ANY,
                    FieldRange::at_least(0.3),
                    FieldRange::ANY,
                ),
                rule(
                    "rolling_hills",
                    FieldRange::ANY,
                    FieldRange::ANY,
                    FieldRange::at_least(0.3),
                ),
            ],
            fallback: "plains".to_owned(),
        },
        ..WorldOptions::default()
    };
    let world = common::world(options).expect("valid World");
    let mut counts = [0; 3];
    for region in regions(20) {
        let fields = world.fields(world.terrain().site(region));
        let (expected, slot) = if fields.ruggedness >= 0.3 {
            ("mountains", 0)
        } else if fields.moisture >= 0.3 {
            ("rolling_hills", 1)
        } else {
            ("plains", 2)
        };
        assert_eq!(world.biome(region).recipe.key, expected, "{fields:?}");
        counts[slot] += 1;
    }
    // Each field decides some regions.
    assert!(counts.iter().all(|&c| c >= 10), "{counts:?}");
}

#[test]
fn neighbours_may_share_a_biome_but_not_a_terrain_seed() {
    let world = common::world(WorldOptions {
        biomes: all_plains(),
        ..WorldOptions::default()
    })
    .expect("valid World");
    let a = RegionKey(IVec2::ZERO).id();
    let b = neighbour(&world, a);
    assert_eq!(world.biome(a).recipe.key, world.biome(b).recipe.key);
    assert_ne!(world.terrain_local_seed(a), world.terrain_local_seed(b));
}

#[test]
fn another_base_seed_or_own_seed_gives_another_world() {
    let world = |base, seed| {
        let options = WorldOptions {
            seed,
            ..WorldOptions::default()
        };
        World::with_biomes(options, common::built_in_biomes(), base).expect("valid World")
    };
    let (a, again) = (world(1, 0), world(1, 0));
    assert_eq!(a.seeds(), again.seeds());
    let (base, own) = (world(2, 0), world(1, 1));

    // Only another base seed changes the specimens.
    assert_ne!(a.seeds().base, base.seeds().base);
    assert_eq!(a.seeds().base, own.seeds().base);

    // The regions, the fields and the land's settings all differ.
    let points = || (0..50).map(|i| DVec2::new(f64::from(i) * 731.0, f64::from(i * i) * 13.0));
    let fields = |world: &World| points().map(|p| world.fields(p)).collect::<Vec<_>>();
    let sites = |world: &World| {
        let sites = regions(6).into_iter().map(|r| world.terrain().site(r));
        sites.collect::<Vec<_>>()
    };
    assert_eq!(fields(&a), fields(&again));
    assert_eq!(sites(&a), sites(&again));
    for b in [base, own] {
        assert_ne!(a.seeds().world, b.seeds().world);
        assert_ne!(fields(&a), fields(&b));
        assert_ne!(sites(&a), sites(&b));
        for region in regions(6) {
            assert_ne!(a.terrain_local_seed(region), b.terrain_local_seed(region));
        }
    }
}

#[test]
fn a_pool_is_as_large_as_any_biome_of_the_world_asks() {
    // Two Biomes that grow the same things, and a third that no region can
    // get.
    let biome = |key: &'static str, variants: u32| {
        let mut recipe = common::biome("pine_glade");
        recipe.key = Cow::Borrowed(key);
        for rule in &mut recipe.biome.ecotope_rules {
            for layer in rule.ecotope.layers.values_mut() {
                for entry in layer.entries.values_mut() {
                    entry.placement.variants = variants;
                }
            }
        }
        recipe
    };
    let list = [biome("plains", 2), biome("few", 3), biome("unused", 9)];
    let options = WorldOptions {
        biomes: all_plains(),
        pins: vec![BiomePin::region(RegionKey(IVec2::ZERO).id(), "few")],
        ..WorldOptions::default()
    };
    let variants = |order: [usize; 3]| -> Vec<u32> {
        let biomes = order.map(|i| list[i].clone()).to_vec();
        let world = World::with_biomes(options.clone(), biomes, 0).expect("valid World");
        let ids = [IVec2::ZERO, IVec2::ONE].map(|key| RegionKey(key).id());
        let of = |id| world.biome(id).recipe.biome.ecotope_rules.clone();
        let layers = ids.into_iter().flat_map(of);
        let layers = layers.flat_map(|rule| rule.ecotope.layers.into_values());
        let entries = layers.flat_map(|layer| layer.entries.into_values());
        entries.map(|entry| entry.placement.variants).collect()
    };
    let sizes = variants([0, 1, 2]);
    assert!(sizes.len() >= 2 && sizes.iter().all(|&size| size == 3));
    assert_eq!(sizes, variants([2, 1, 0]));
}

#[test]
fn pinned_regions_keep_their_biome() {
    let options = |seed, rules| WorldOptions {
        seed,
        biomes: rules,
        pins: vec![BiomePin::region(
            RegionKey(IVec2::new(1, -1)).id(),
            "mountains",
        )],
        ..WorldOptions::default()
    };
    let pinned = RegionKey(IVec2::new(1, -1)).id();
    for world in [
        common::world(options(0, all_plains())),
        common::world(options(9, all_plains())),
        common::world(options(0, BiomeRules::default())),
    ] {
        let world = world.expect("valid World");
        let biome = world.biome(pinned);
        assert_eq!(biome.recipe.key, "mountains");
        assert!(biome.pinned);
    }

    // In an all-plains World, only the pinned region has mountains, and
    // its land uses the mountains' Terrain.
    let world = common::world(options(3, all_plains())).expect("valid World");
    for region in regions(6).into_iter().filter(|&r| r != pinned) {
        let biome = world.biome(region);
        assert_eq!(biome.recipe.key, "plains");
        assert!(!biome.pinned);
    }
    let mut expected = common::terrain("mountains").terrain.clone();
    expected.default_seed = world_seed(0, 3);
    assert_eq!(world.terrain().terrain_options(pinned), Ok(expected));
}

#[test]
fn a_pin_at_a_point_stays_at_its_place() {
    // Whatever the region size and seed, the region holding the point is
    // the pinned one, and only that region.
    let p = DVec2::new(5100.0, -3300.0);
    for (size, seed) in [(4000.0, 0), (6000.0, 0), (4000.0, 8)] {
        let world = common::world(WorldOptions {
            seed,
            regions: procgena_terrain::RegionGraphOptions {
                size,
                ..WorldOptions::default().regions
            },
            biomes: all_plains(),
            pins: vec![BiomePin::at(p, "mountains")],
            ..WorldOptions::default()
        })
        .expect("valid World");
        let pinned = world.region_at(p);
        let biome = world.biome(pinned);
        assert_eq!(biome.recipe.key, "mountains", "size {size}, seed {seed}");
        assert!(biome.pinned);
        let other = neighbour(&world, pinned);
        assert_eq!(world.biome(other).recipe.key, "plains");
    }
}

#[test]
fn seeds_are_stable() {
    // Reference values worked out outside the crate.
    let make = |options| World::with_biomes(options, common::built_in_biomes(), 42);
    let world = make(WorldOptions {
        seed: 3,
        ..WorldOptions::default()
    })
    .expect("valid World");
    let region = RegionKey(IVec2::new(3, -2)).id();
    assert_eq!(region, RegionId(0x3_ffff_fffe));
    assert_eq!(world.seeds().base, 42);
    assert_eq!(world.seeds().world, 0x7bc7_1861);
    assert_eq!(world.terrain_local_seed(region), 0x0e8d_9d45);

    // Only the two seeds and the region move them: not the rules, the pins
    // or the scale.
    let other = make(WorldOptions {
        seed: 3,
        scale: WorldScale {
            horizontal: 2.0,
            vertical: 1.5,
        },
        biomes: all_plains(),
        pins: vec![BiomePin::region(region, "mountains")],
        ..WorldOptions::default()
    })
    .expect("valid World");
    assert_eq!(world.seeds(), other.seeds());
    for r in regions(4) {
        assert_eq!(world.terrain_local_seed(r), other.terrain_local_seed(r));
    }
}

#[test]
fn one_terrain_recipe_gives_each_region_its_own_land() {
    // Plains everywhere, and a second Biome on the plains' Terrain.
    let steppe = BiomeRecipe {
        key: Cow::Borrowed("steppe"),
        name: Cow::Borrowed("Steppe"),
        description: Cow::Borrowed("Plains under another name."),
        group: Cow::Borrowed("Test"),
        biome: common::biome("plains").biome,
        default_seed: 0,
    };
    let mut biomes: Vec<BiomeRecipe> = common::built_in_biomes();
    biomes.push(steppe);
    let region = RegionKey(IVec2::ZERO).id();
    let world = |pin: &str| {
        World::with_biomes(
            WorldOptions {
                seed: 5,
                biomes: all_plains(),
                pins: vec![BiomePin::region(region, pin)],
                ..WorldOptions::default()
            },
            biomes.clone(),
            0,
        )
        .expect("valid World")
    };
    let plains = world("plains");
    let steppe = world("steppe");
    assert_eq!(steppe.biome(region).recipe.key, "steppe");

    // Two regions on one recipe have the same settings, World seed
    // included, but their own local seeds.
    let other = neighbour(&plains, region);
    let here = plains.terrain().terrain_options(region).expect("valid");
    let there = plains.terrain().terrain_options(other).expect("valid");
    assert_eq!(here, there);
    assert_eq!(here.default_seed, world_seed(0, 5));
    let seed = plains.terrain_local_seed(region);
    assert_ne!(seed, plains.terrain_local_seed(other));

    // The same settings give different land around each region's site.
    let elevation = plains.terrain().elevation();
    let ground = TerrainGenerator::new(here.clone())
        .expect("valid")
        .with_elevation(elevation.clone());
    let relief = |region| -> Vec<u32> {
        let site = plains.terrain().site(region);
        (0..11 * 11)
            .map(|k| site + DVec2::new(f64::from(k % 11), f64::from(k / 11)) * 60.0)
            .map(|p| (ground.natural_height(p) - elevation.height(p)).to_bits())
            .collect()
    };
    assert_ne!(relief(region), relief(other));

    // Switching the region to another Biome on the same Terrain keeps the
    // settings and seeds its land comes from.
    assert_eq!(steppe.terrain().terrain_options(region), Ok(here));
    assert_eq!(steppe.terrain_local_seed(region), seed);
}

#[test]
fn scale_stretches_e_and_the_fields() {
    // A tilt besides the layers, with a slope limit steep enough for every
    // scale below.
    let elevation = ElevationOptions {
        max_slope: 0.3,
        tilt: DVec2::new(0.004, -0.002),
        ..ElevationOptions::default()
    };
    let bump = procgena_terrain::HeightBump {
        centre: DVec2::new(3000.0, -2000.0),
        radius: 5000.0,
        height: 60.0,
    };
    let with_bumps = |horizontal, vertical, bumps: Vec<procgena_terrain::HeightBump>| {
        common::world(WorldOptions {
            elevation: ElevationOptions {
                bumps,
                ..elevation.clone()
            },
            scale: WorldScale {
                horizontal,
                vertical,
            },
            ..WorldOptions::default()
        })
        .expect("valid World")
    };
    let at = |horizontal, vertical| with_bumps(horizontal, vertical, Vec::new());
    let one = at(1.0, 1.0);
    let scaled = at(2.0, 3.0);
    for i in 0..50 {
        let p = DVec2::new(
            f64::from(i) * 731.0 - 9000.0,
            f64::from(i * i) * 13.0 - 4000.0,
        );
        let (a, b) = (one.fields(p), scaled.fields(p * 2.0));
        assert_eq!(a.ruggedness, b.ruggedness, "at {p}");
        assert_eq!(a.moisture, b.moisture, "at {p}");
        let e = f64::from(a.elevation) * 3.0;
        assert!(
            (f64::from(b.elevation) - e).abs() <= 1e-3 * e.abs().max(1.0),
            "at {p}: {} against {e}",
            b.elevation
        );
    }

    // A bump is placed by hand in real metres: at any scale it adds its
    // full height at its centre, and nothing beyond its radius.
    let bumped = with_bumps(2.0, 3.0, vec![bump]);
    let rise = |p: DVec2| bumped.fields(p).elevation - scaled.fields(p).elevation;
    assert!((rise(bump.centre) - bump.height).abs() < 1e-3);
    let outside = bump.centre + DVec2::new(bump.radius + 1.0, 0.0);
    assert_eq!(rise(outside), 0.0);

    // The rules' elevation bounds follow the vertical scale, so a World
    // made only taller picks the same Biomes.
    let taller = at(1.0, 2.0);
    for region in regions(10) {
        assert_eq!(
            one.biome(region).recipe.key,
            taller.biome(region).recipe.key
        );
    }
}

#[test]
fn every_scale_class_builds_a_world() {
    for recipe in common::world_recipes() {
        let world =
            common::world(recipe.world.clone()).unwrap_or_else(|e| panic!("{}: {e}", recipe.key));
        let biome = world.biome_at(DVec2::new(100.0, 200.0));
        assert!(!biome.pinned, "{}", recipe.key);
    }
    assert_eq!(
        common::world_recipe("medium_small").world,
        WorldOptions::default()
    );
}

#[test]
fn the_default_is_valheim_sized_and_medium_keeps_the_old_land() {
    // The default World builds E at Valheim scale, once: 200 m continents
    // 75 km apart and 60 m uplands 20 km apart, on 2 km regions.
    let default = WorldOptions::default();
    let e = default.scaled_elevation();
    assert_eq!(e, ElevationOptions::default());
    assert_eq!(
        (e.continents.height, e.continents.wavelength),
        (200.0, 75_000.0)
    );
    assert_eq!((e.uplift.height, e.uplift.wavelength), (60.0, 20_000.0));
    assert_eq!(default.regions.size, 2000.0);

    // The medium class at scale 2 gives exactly the E, selector fields and
    // rules of the earlier medium-scale default.
    let medium = common::world_recipe("medium");
    let medium = &medium.world;
    assert_eq!(medium.scaled_elevation(), fixtures::elevation_medium());
    assert_eq!(medium.regions, fixtures::regions_medium());
    let horizontal = medium.scale.horizontal;
    let fields = &medium.fields;
    assert_eq!(
        f64::from(fields.ruggedness.wavelength) * horizontal,
        12_000.0
    );
    assert_eq!(f64::from(fields.moisture.wavelength) * horizontal, 20_000.0);
    let lowest = medium.biomes.rules[0]
        .elevation
        .min
        .expect("mountains need high land");
    assert_eq!(f64::from(lowest) * medium.scale.vertical, 150.0);
}

#[test]
fn world_files_round_trip() {
    // A pin on a region west of the origin has an id above `i64::MAX`.
    let region = RegionKey(IVec2::new(-3, 2)).id();
    assert!(region.0 > i64::MAX as u64);
    let mut recipe = (*common::world_recipe("large")).clone();
    recipe.key = Cow::Borrowed("mine");
    recipe.world.seed = 77;
    recipe
        .world
        .pins
        .push(BiomePin::region(region, "mountains"));
    recipe
        .world
        .pins
        .push(BiomePin::at(DVec2::new(-1234.5, 678.0), "rolling_hills"));
    // A bump and a tilt, which are written as `[x, z]`.
    recipe.world.elevation.tilt = DVec2::new(0.001, -0.002);
    recipe
        .world
        .elevation
        .bumps
        .push(procgena_terrain::HeightBump {
            centre: DVec2::new(-500.0, 2500.0),
            radius: 4000.0,
            height: 40.0,
        });
    recipe.world.biomes.rules[0].moisture = FieldRange {
        min: Some(-0.5),
        max: Some(0.75),
    };
    let text = recipe.to_yaml(Some(&common::world_recipe("large")));
    let read = common::library()
        .read::<WorldRecipe>("mine", &text)
        .expect("written file reads back");
    assert_eq!(read.world, recipe.world, "{text}");

    // A file changes one value and keeps the rest of its base.
    let read = common::library()
        .read::<WorldRecipe>(
            "wider",
            "base: medium_small\nworld:\n  scale:\n    horizontal: 2.0\n",
        )
        .expect("valid file");
    assert_eq!(read.world.scale.horizontal, 2.0);
    assert_eq!(read.world.scale.vertical, 1.0);
    assert_eq!(read.world.regions, WorldOptions::default().regions);

    // A file that makes E too steep is refused.
    let steep = common::library().read::<WorldRecipe>(
        "taller",
        "base: medium_small\nworld:\n  scale:\n    vertical: 2.0\n",
    );
    assert!(steep.is_err());
}

#[test]
fn bad_settings_are_refused() {
    let refused = |options: WorldOptions| common::world(options).map(|_| ()).unwrap_err();
    assert!(matches!(
        refused(WorldOptions {
            scale: WorldScale {
                horizontal: f64::NAN,
                vertical: 1.0,
            },
            ..WorldOptions::default()
        }),
        WorldError::Options(WorldOptionsError::Scale(_))
    ));
    assert_eq!(
        refused(WorldOptions {
            biomes: BiomeRules {
                rules: Vec::new(),
                fallback: "Plains".to_owned(),
            },
            ..WorldOptions::default()
        }),
        WorldError::UnknownBiome("Plains".to_owned())
    );
    // Two pins on one region, one by id and one by a point inside it.
    let region = RegionKey(IVec2::ZERO).id();
    let site = common::world(WorldOptions::default())
        .expect("valid World")
        .terrain()
        .site(region);
    assert_eq!(
        refused(WorldOptions {
            pins: vec![
                BiomePin::region(region, "plains"),
                BiomePin::at(site, "mountains"),
            ],
            ..WorldOptions::default()
        }),
        WorldError::DuplicatePin(region)
    );
    // A pin must give a point or an id, not both or neither.
    let both = BiomePin {
        region: Some(4),
        ..BiomePin::at(DVec2::ZERO, "plains")
    };
    let neither = BiomePin {
        at: None,
        region: None,
        biome: "plains".to_owned(),
    };
    let too_far = BiomePin::at(DVec2::new(1e300, 0.0), "plains");
    for pin in [both, neither, too_far] {
        assert_eq!(
            refused(WorldOptions {
                pins: vec![BiomePin::region(region, "plains"), pin],
                ..WorldOptions::default()
            }),
            WorldError::Options(WorldOptionsError::Pin(1))
        );
    }
    let mut rules = BiomeRules::default();
    rules.rules[1].elevation = FieldRange {
        min: Some(10.0),
        max: Some(5.0),
    };
    assert_eq!(
        refused(WorldOptions {
            biomes: rules,
            ..WorldOptions::default()
        }),
        WorldError::Options(WorldOptionsError::Rule(1))
    );
    // E made steeper than its limit by the scale.
    assert!(matches!(
        refused(WorldOptions {
            scale: WorldScale {
                horizontal: 1.0,
                vertical: 3.0,
            },
            ..WorldOptions::default()
        }),
        WorldError::Options(WorldOptionsError::Elevation(_))
    ));
    let plains = common::biome("plains");
    let twice: Vec<BiomeRecipe> = vec![plains.clone(), plains.clone()];
    assert_eq!(
        World::with_biomes(WorldOptions::default(), twice, 0)
            .map(|_| ())
            .unwrap_err(),
        WorldError::DuplicateBiome("plains".to_owned())
    );
}

#[test]
fn the_ground_mesh_setting_reaches_the_terrain_and_round_trips() {
    use procgena_terrain::lookup::BlendSource;
    use procgena_terrain::tin::{DomainTolerance, TinTolerance};
    use procgena_world::{GroundMesh, GroundMeshLevel};

    // A World's ground mesh is built within its own level, with its own
    // error for open land.
    let ground_mesh = GroundMesh {
        level: GroundMeshLevel::LowPoly,
        error: Some(1.5),
    };
    let world = common::world(WorldOptions {
        ground_mesh,
        ..WorldOptions::default()
    })
    .unwrap();
    let expected = TinTolerance {
        general: DomainTolerance {
            height: 1.5,
            ..TinTolerance::LOW_POLY.general
        },
        ..TinTolerance::LOW_POLY
    };
    assert_eq!(world.terrain().mesh_tolerance(), expected);
    assert_eq!(
        common::world(WorldOptions::default())
            .unwrap()
            .terrain()
            .mesh_tolerance(),
        TinTolerance::GENERAL
    );

    // Written to a file and read back.
    let mut recipe = (*common::world_recipe("large")).clone();
    recipe.key = Cow::Borrowed("mine");
    recipe.world.ground_mesh = ground_mesh;
    let text = recipe.to_yaml(Some(&common::world_recipe("large")));
    let read = common::library()
        .read::<WorldRecipe>("mine", &text)
        .expect("written file reads back");
    assert_eq!(read.world.ground_mesh, ground_mesh);

    // An error that isn't positive is refused.
    let bad = WorldOptions {
        ground_mesh: GroundMesh {
            error: Some(0.0),
            ..GroundMesh::default()
        },
        ..WorldOptions::default()
    };
    assert_eq!(
        common::world(bad).map(|_| ()).unwrap_err(),
        WorldError::Options(WorldOptionsError::GroundMeshError(0.0))
    );
}
