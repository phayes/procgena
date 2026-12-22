//! Weighted Biome selection in a World: it agrees with the land, checks its
//! settings, reads and writes `.world.yml`, and leaves rule-based Worlds
//! alone.

mod common;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use glam::IVec2;
use procgena_biome::BiomeRecipe;
use procgena_terrain::{RegionId, RegionKey, lookup};
use procgena_world::{
    BiomePin, BiomeSelectionOptions, BiomeSuitability, CompatibilityPair, FieldPreference,
    SelectionError, World, WorldError, WorldOptions, WorldOptionsError, WorldRecipe,
};

fn key(x: i32, z: i32) -> RegionId {
    RegionKey(IVec2::new(x, z)).id()
}

/// The default World with the default weighted selection.
fn weighted(seed: u32) -> WorldOptions {
    WorldOptions {
        seed,
        biome_selection: Some(BiomeSelectionOptions::default()),
        ..WorldOptions::default()
    }
}

/// The regions of an `n` × `n` patch of lattice cells from the origin.
fn patch(n: i32) -> Vec<RegionId> {
    (0..n)
        .flat_map(|z| (0..n).map(move |x| key(x, z)))
        .collect()
}

#[test]
fn every_query_gives_the_same_biome() {
    let world = common::world(weighted(4)).expect("valid World");
    let ids = patch(8);
    let many = world.biomes(&ids);
    let mut counts = BTreeMap::new();
    for (&id, batch) in ids.iter().zip(&many) {
        let one = world.biome(id);
        assert_eq!(one.recipe.key, batch.recipe.key);
        assert_eq!(one.fields, batch.fields);
        assert_eq!(one.seed, batch.seed);
        assert!(!one.pinned);
        let at = world.biome_at(world.terrain().site(id));
        assert_eq!(at.region, id);
        assert_eq!(at.recipe.key, one.recipe.key);
        *counts.entry(one.recipe.key.to_string()).or_insert(0) += 1;
    }
    // The default settings use more than one Biome over 64 regions.
    assert!(counts.len() > 1, "{counts:?}");
}

#[test]
fn the_land_takes_the_selected_biomes_terrain() {
    let seed = 12;
    let world = common::world(weighted(seed)).expect("valid World");
    let mut keys = BTreeSet::new();
    for region in patch(10) {
        let recipe = world.biome(region).recipe;
        let mut expected = recipe.biome.terrain_options(seed);
        expected.default_seed = seed;
        let used = world.terrain().terrain_options(region).expect("valid");
        assert_eq!(used, expected, "{}", recipe.key);
        keys.insert(recipe.key.clone());
    }
    assert!(keys.len() > 1, "{keys:?}");
}

#[test]
fn weighted_regions_are_uneven_and_keep_their_six_lattice_neighbours() {
    // The jitter asked for is far above what a weighted World uses.
    let mut options = weighted(12);
    options.regions.jitter = 0.8;
    let regular = options.regions.size;
    let world = common::world(options).expect("valid World");
    let mut distances = Vec::new();
    for id in patch(8) {
        let sides = world.terrain().outline(id, 50.0).expect("in range");

        // Exactly the six lattice neighbours, each along one side.
        let mut beside: Vec<RegionKey> = sides.iter().map(|side| side.neighbour).collect();
        beside.sort_unstable();
        assert_eq!(beside, RegionKey::from_id(id).lattice_neighbours());

        // Each region is on the other side of its neighbours' borders.
        for side in &sides {
            let theirs = world
                .terrain()
                .outline(side.neighbour.id(), 50.0)
                .expect("in range");
            assert!(theirs.iter().any(|s| s.neighbour.id() == id));
            let apart = world.terrain().site(id) - world.terrain().site(side.neighbour.id());
            distances.push(apart.length());
        }
    }

    // On a regular lattice every distance would be the region size.
    let (low, high) = distances
        .iter()
        .fold((f64::INFINITY, 0.0_f64), |(low, high), &d| {
            (low.min(d), high.max(d))
        });
    assert!(
        low < 0.9 * regular && high > 1.1 * regular,
        "{low} to {high}"
    );
}

#[test]
fn borders_wander_between_equal_biomes_as_between_different_ones() {
    let world = common::world(weighted(12)).expect("valid World");
    let mut wandering = [0, 0];
    for id in patch(6) {
        for side in world.terrain().outline(id, 50.0).expect("in range") {
            // How far the border strays from the line between its corners.
            let (a, b) = (side.line[0], *side.line.last().unwrap());
            let along = (b - a).normalize();
            let off = side
                .line
                .iter()
                .map(|&p| (p - a).perp_dot(along).abs())
                .fold(0.0, f64::max);
            let same = world.biome(side.neighbour.id()).recipe.key == world.biome(id).recipe.key;
            wandering[usize::from(same)] += usize::from(off > 5.0);
        }
    }
    assert!(wandering.iter().all(|&n| n > 10), "{wandering:?}");
}

#[test]
fn region_shapes_dont_change_the_biomes() {
    // Biomes are drawn from the regular lattice, so neither the jitter nor
    // the warp moves them.
    let ids = patch(12);
    let keys = |jitter: f64, amplitude: f64| -> Vec<String> {
        let mut options = weighted(9);
        options.regions.jitter = jitter;
        options.regions.warp.amplitude = amplitude;
        options.regions.warp.wavelength = 1600.0;
        let world = common::world(options).expect("valid World");
        let biomes = world.biomes(&ids);
        biomes.iter().map(|b| b.recipe.key.to_string()).collect()
    };
    let regular = keys(0.0, 0.0);
    assert_eq!(regular, keys(0.8, 0.0));
    assert_eq!(regular, keys(0.25, 100.0));
}

#[test]
fn a_point_pin_follows_the_borders_as_drawn() {
    // Points just inside a border as it runs on the ground pin that region,
    // even where the straight border before warping runs the other side of
    // them.
    let options = weighted(12);
    let world = common::world(options.clone()).expect("valid World");
    let land = world.terrain();
    let mut moved = 0;
    for id in patch(3) {
        for side in land.outline(id, 50.0).expect("in range") {
            let middle = side.line[side.line.len() / 2];
            let site = land.site(id);
            let p = middle + (site - middle).normalize() * 2.0;
            if world.region_at(p) != id {
                // The border runs almost towards the site here.
                continue;
            }
            let pinned = common::world(WorldOptions {
                pins: vec![BiomePin::at(p, "mountains")],
                ..options.clone()
            })
            .expect("valid World");
            assert!(pinned.biome(id).pinned, "{p}");
            assert_eq!(pinned.biome_at(p).recipe.key, "mountains");
            let straight = lookup::owner(land.graph(), p).expect("in range");
            moved += usize::from(straight.id() != id);
        }
    }
    assert!(moved > 0, "no border was warped past its pin");
}

#[test]
fn threads_and_query_order_dont_change_biomes() {
    let world = common::world(weighted(31)).expect("valid World");
    let ids = patch(12);
    let alone: Vec<String> = world
        .biomes(&ids)
        .iter()
        .map(|b| b.recipe.key.to_string())
        .collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|t| {
                let (world, ids) = (&world, &ids);
                scope.spawn(move || {
                    // Each thread in its own order, some one at a time and
                    // some in uneven batches.
                    let mut order: Vec<usize> = (0..ids.len()).collect();
                    order.rotate_left(t * ids.len() / 4);
                    if t % 2 == 1 {
                        order.reverse();
                    }
                    let mut out = vec![String::new(); ids.len()];
                    for chunk in order.chunks(1 + 7 * t) {
                        let batch: Vec<RegionId> = chunk.iter().map(|&i| ids[i]).collect();
                        for (&i, biome) in chunk.iter().zip(world.biomes(&batch)) {
                            out[i] = biome.recipe.key.to_string();
                        }
                    }
                    out
                })
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), alone);
        }
    });
}

#[test]
fn the_catalogue_order_doesnt_matter() {
    let ids = patch(6);
    let forward = common::world(weighted(2)).expect("valid World");
    let mut reversed: Vec<BiomeRecipe> = common::built_in_biomes();
    reversed.reverse();
    let backward = World::with_biomes(weighted(2), reversed).expect("valid World");
    for (x, y) in forward.biomes(&ids).iter().zip(backward.biomes(&ids)) {
        assert_eq!(x.recipe.key, y.recipe.key);
    }
}

#[test]
fn a_pin_may_name_a_biome_that_is_never_drawn() {
    // A fourth Biome, on the plains' Terrain, that only a pin uses.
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
    let pinned = key(2, 3);
    let world = World::with_biomes(
        WorldOptions {
            pins: vec![BiomePin::region(pinned, "steppe")],
            ..weighted(6)
        },
        biomes,
    )
    .expect("valid World");
    let pin = world.biome(pinned);
    assert!(pin.pinned);
    assert_eq!(pin.recipe.key, "steppe");
    for biome in world.biomes(&patch(8)) {
        if biome.region != pinned {
            assert_ne!(biome.recipe.key, "steppe");
        }
    }
}

#[test]
fn pins_hold_in_weighted_worlds() {
    let pinned = key(-1, 4);
    let world = common::world(WorldOptions {
        pins: vec![BiomePin::region(pinned, "plains")],
        biome_selection: Some(BiomeSelectionOptions {
            suitability: BTreeMap::from([("mountains".to_owned(), BiomeSuitability::default())]),
            ..BiomeSelectionOptions::default()
        }),
        ..WorldOptions::default()
    })
    .expect("valid World");
    assert_eq!(world.biome(pinned).recipe.key, "plains");
    assert!(world.biome(pinned).pinned);
    assert_eq!(world.biome(key(0, 4)).recipe.key, "mountains");
}

#[test]
fn every_scale_class_builds_a_weighted_world() {
    for recipe in common::world_recipes() {
        let world = common::world(WorldOptions {
            biome_selection: Some(BiomeSelectionOptions::default()),
            ..recipe.world.clone()
        })
        .expect("valid World");
        assert_eq!(world.biomes(&patch(3)).len(), 9);
    }
}

#[test]
fn bad_selection_settings_are_refused() {
    let refused = |change: &dyn Fn(&mut BiomeSelectionOptions)| {
        let mut selection = BiomeSelectionOptions::default();
        change(&mut selection);
        common::world(WorldOptions {
            biome_selection: Some(selection),
            ..WorldOptions::default()
        })
        .map(|_| ())
        .unwrap_err()
    };
    let selection = |e| WorldError::Options(WorldOptionsError::Selection(e));
    assert_eq!(
        refused(&|s| s.version = 2),
        selection(SelectionError::Version(2))
    );
    assert_eq!(
        refused(&|s| s.iterations = 9),
        selection(SelectionError::Iterations(9))
    );
    assert_eq!(
        refused(&|s| s.temperature = 0.0),
        selection(SelectionError::Temperature(0.0))
    );
    assert!(matches!(
        refused(&|s| s.neighbour_strength = f64::NAN),
        WorldError::Options(WorldOptionsError::Selection(
            SelectionError::NeighbourStrength(_)
        ))
    ));
    assert_eq!(
        refused(&|s| s.neighbour_strength = -1.0),
        selection(SelectionError::NeighbourStrength(-1.0))
    );
    assert_eq!(
        refused(&|s| s.suitability.clear()),
        selection(SelectionError::NoCandidates)
    );
    assert_eq!(
        refused(&|s| s.suitability.get_mut("plains").unwrap().prevalence = 0.0),
        selection(SelectionError::Prevalence("plains".to_owned()))
    );
    assert_eq!(
        refused(&|s| {
            s.suitability.get_mut("mountains").unwrap().moisture = Some(FieldPreference {
                centre: 0.0,
                spread: 0.0,
            })
        }),
        selection(SelectionError::Preference(
            "mountains".to_owned(),
            "moisture"
        ))
    );
    assert_eq!(
        refused(&|s| s.compatibility.default = f64::INFINITY),
        selection(SelectionError::DefaultWeight(f64::INFINITY))
    );
    assert_eq!(
        refused(&|s| s.compatibility.pairs[2].weight = 0.0),
        selection(SelectionError::PairWeight(2))
    );
    // A pair repeated the other way round, even with the same weight.
    assert_eq!(
        refused(&|s| s.compatibility.pairs.push(CompatibilityPair {
            a: "rolling_hills".to_owned(),
            b: "plains".to_owned(),
            weight: 0.9,
        })),
        selection(SelectionError::DuplicatePair(6))
    );
    // Unknown keys, as candidates or in pairs.
    assert_eq!(
        refused(&|s| {
            s.suitability
                .insert("tundra".to_owned(), BiomeSuitability::default());
        }),
        WorldError::UnknownBiome("tundra".to_owned())
    );
    assert_eq!(
        refused(&|s| s.compatibility.pairs[0].b = "tundra".to_owned()),
        WorldError::UnknownBiome("tundra".to_owned())
    );
}

#[test]
fn weighted_settings_round_trip_through_world_files() {
    let mut recipe = (*common::world_recipe("medium")).clone();
    recipe.key = Cow::Borrowed("weighted");
    recipe.world.biome_selection = Some(BiomeSelectionOptions::default());
    let text = recipe.to_yaml(Some(&common::world_recipe("medium")));
    assert!(text.contains("biome_selection"), "{text}");
    let read = common::library()
        .read::<WorldRecipe>("weighted", &text)
        .expect("written file reads back");
    assert_eq!(read.world, recipe.world, "{text}");

    // Rule-based Worlds write no selection at all.
    let text = common::world_recipe("medium").to_yaml(None);
    assert!(!text.contains("biome_selection"), "{text}");

    // A hand-written file, as the docs show it.
    let read = common::library()
        .read::<WorldRecipe>(
            "hand",
            "base: medium_small
world:
  biome_selection:
    version: 1
    iterations: 2
    temperature: 0.5
    neighbour_strength: 1.0
    suitability:
      plains: { prevalence: 1.0 }
      mountains: { prevalence: 0.5, elevation: { centre: 150.0, spread: 80.0 } }
    compatibility:
      default: 0.5
",
        )
        .expect("valid file");
    let selection = read.world.biome_selection.expect("selection read");
    assert_eq!(selection.iterations, 2);
    assert_eq!(selection.suitability.len(), 2);
    assert!(selection.compatibility.pairs.is_empty());

    // Unknown fields and an unsupported version are refused.
    for bad in [
        "base: medium_small\nworld:\n  biome_selection:\n    version: 1\n    iterations: 1\n    \
         temperature: 1.0\n    neighbour_strength: 1.0\n    suitability: { plains: { prevalence: 1.0 } }\n    \
         compatibility: { default: 1.0 }\n    passes: 3\n",
        "base: medium_small\nworld:\n  biome_selection:\n    version: 7\n    iterations: 1\n    \
         temperature: 1.0\n    neighbour_strength: 1.0\n    suitability: { plains: { prevalence: 1.0 } }\n    \
         compatibility: { default: 1.0 }\n",
    ] {
        assert!(
            common::library().read::<WorldRecipe>("bad", bad).is_err(),
            "{bad}"
        );
    }

    // A Biome listed twice under `suitability` is refused, not merged.
    let twice = "base: medium_small\nworld:\n  biome_selection:\n    version: 1\n    iterations: 1\n    \
         temperature: 1.0\n    neighbour_strength: 1.0\n    suitability:\n      plains: { prevalence: 1.0 }\n      \
         plains: { prevalence: 2.0 }\n    compatibility: { default: 1.0 }\n";
    assert!(
        common::library()
            .read::<WorldRecipe>("twice", twice)
            .is_err()
    );
}

#[test]
fn rule_based_worlds_ignore_the_selection_code() {
    // Without `biome_selection`, a World's Biomes come from its rules,
    // exactly as before: mountains pinned in an all-plains World.
    let pinned = key(0, 0);
    let world = common::world(WorldOptions {
        biomes: procgena_world::BiomeRules {
            rules: Vec::new(),
            fallback: "plains".to_owned(),
        },
        pins: vec![BiomePin::region(pinned, "mountains")],
        ..WorldOptions::default()
    })
    .expect("valid World");
    assert_eq!(world.biome(pinned).recipe.key, "mountains");
    for biome in world.biomes(&patch(5)) {
        if biome.region != pinned {
            assert_eq!(biome.recipe.key, "plains");
        }
        // The rules read the fields at the region's own site.
        assert_eq!(
            biome.fields,
            world.fields(world.terrain().site(biome.region))
        );
    }
}

#[test]
fn inspector_reports_conditional_probabilities_and_pins() {
    let id = key(-2, 3);
    let mut o = weighted(27);
    let s = o.biome_selection.as_mut().unwrap();
    s.iterations = 1;
    s.neighbour_strength = 1.;
    s.temperature = 1.;
    s.suitability = BTreeMap::from([
        (
            "desert".to_owned(),
            BiomeSuitability {
                prevalence: 2.,
                ..Default::default()
            },
        ),
        ("plains".to_owned(), BiomeSuitability::default()),
    ]);
    s.compatibility.default = 1.;
    s.compatibility.pairs = vec![CompatibilityPair {
        a: "desert".into(),
        b: "mountains".into(),
        weight: 0.125,
    }];
    for neighbour in RegionKey::from_id(id).lattice_neighbours() {
        o.pins.push(BiomePin::region(neighbour.id(), "mountains"));
    }
    let w = common::world(o).unwrap();
    // Six mountain neighbours give desert a multiplier of 1/8.
    // With weight 2, its odds against plains are 1:4.
    let p = w.biome_probabilities(id);
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].0.key, "desert");
    assert!((p[0].1 - 0.2).abs() < 1e-12);
    let pinned = w.biome_probabilities(key(-1, 3));
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].0.key, "mountains");
    assert_eq!(pinned[0].1, 1.);
}

#[test]
fn landscape_worlds_draw_their_landmarks_and_reload() {
    let ids: Vec<_> = (-10..=10)
        .flat_map(|z| (-10..=10).map(move |x| key(x, z)))
        .collect();
    for (recipe, landmarks) in [
        (
            common::world_recipe("archipelago"),
            ["islands", "shallow_ocean", "deep_ocean"],
        ),
        (
            common::world_recipe("rain_shadow"),
            ["desert", "badlands", "dunes"],
        ),
        (
            common::world_recipe("headlands"),
            ["mountains", "plains", "islands"],
        ),
    ] {
        let text = recipe.to_yaml(None);
        let read = common::library()
            .read::<WorldRecipe>("landscape", &text)
            .unwrap();
        assert_eq!(read.world, recipe.world);
        let world = common::world(read.world).unwrap();
        let biomes = world.biomes(&ids);
        for k in landmarks {
            assert!(
                biomes.iter().filter(|b| b.recipe.key == k).count() >= 5,
                "{} lacks {k}",
                recipe.key
            );
        }
    }
}
