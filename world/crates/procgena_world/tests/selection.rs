//! Weighted Biome selection in a World: it agrees with the land, checks its
//! settings, reads and writes `.world.yml`, and leaves rule-based Worlds
//! alone.

mod common;

use std::borrow::Cow;
use std::collections::BTreeMap;

use glam::{DVec2, IVec2};
use procgena_biome::BiomeRecipe;
use procgena_terrain::{FeatureTier, RegionId, RegionKey};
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
fn the_land_takes_the_selected_biomes_terrain_and_joins_at_borders() {
    let seed = 12;
    let world = common::world(weighted(seed)).expect("valid World");

    // Two neighbouring regions with different Biomes.
    let ids = patch(10);
    let biomes = world.biomes(&ids);
    let (a, b) = ids
        .iter()
        .zip(&biomes)
        .find_map(|(&id, biome)| {
            world.terrain().region(id).edges.iter().find_map(|edge| {
                let n = edge.neighbor?;
                (world.biome(n).recipe.key != biome.recipe.key).then_some((id, n))
            })
        })
        .expect("some neighbours differ");

    // Each region's land is built from its Biome's Terrain.
    for region in [a, b] {
        let terrain = world
            .terrain()
            .terrain_tier(region, FeatureTier::Rough)
            .expect("region builds");
        let recipe = world.biome(region).recipe;
        let mut expected = recipe.biome.terrain_options(seed);
        expected.default_seed = seed;
        assert_eq!(terrain.generator().options(), &expected, "{}", recipe.key);
    }

    // The land is continuous across their shared border.
    let edge = world
        .terrain()
        .region(a)
        .edges
        .iter()
        .find(|e| e.neighbor == Some(b))
        .expect("a and b share an edge")
        .clone();
    for pair in edge.polyline.windows(2) {
        let p = (pair[0] + pair[1]) / 2.0;
        let across = (pair[1] - pair[0]).perp().normalize() * 0.05;
        let (h0, h1) = (
            world.terrain().height(p - across),
            world.terrain().height(p + across),
        );
        assert!((h0 - h1).abs() < 0.5, "{h0} vs {h1} at {p}");
    }
}

#[test]
fn weighted_regions_are_lattice_hexagons_warped_only_between_biomes() {
    let world = common::world(weighted(12)).expect("valid World");
    let warp = world.options().regions.warp.amplitude;
    let (mut straight, mut wiggly) = (0, 0);
    for id in patch(8) {
        let region = world.terrain().region(id);
        let biome = world.biome(id).recipe.key.clone();

        // Exactly the six lattice neighbours, each a corner-to-corner edge.
        let mut beside: Vec<RegionId> = region.edges.iter().map(|e| e.neighbor.unwrap()).collect();
        beside.sort_unstable();
        let mut lattice: Vec<RegionId> = RegionKey::from_id(id)
            .lattice_neighbours()
            .map(RegionKey::id)
            .to_vec();
        lattice.sort_unstable();
        assert_eq!(beside, lattice);

        for edge in &region.edges {
            let n = edge.neighbor.unwrap();
            // Both sides hold the same edge.
            let theirs = world.terrain().region(n);
            let theirs = theirs.edges.iter().find(|e| e.id == edge.id).unwrap();
            assert_eq!(theirs.polyline, edge.polyline);

            // Straight between equal Biomes, warped otherwise.
            let chord = (edge.polyline[0], *edge.polyline.last().unwrap());
            let off = edge
                .polyline
                .iter()
                .map(|&p| {
                    let d = (chord.1 - chord.0).normalize();
                    (p - chord.0).perp_dot(d).abs()
                })
                .fold(0.0, f64::max);
            if world.biome(n).recipe.key == biome {
                assert_eq!(edge.polyline.len(), 2, "{id:?} | {n:?}");
                straight += 1;
            } else {
                assert!(off <= warp + 1e-9);
                if off > 1.0 {
                    wiggly += 1;
                }
            }
        }
    }
    assert!(
        straight > 0 && wiggly > 0,
        "{straight} straight, {wiggly} wiggly"
    );
}

#[test]
fn a_point_pin_uses_the_outline_before_warping() {
    // Look along a warped border for a point that the warp hands to the
    // region across it.
    let options = weighted(12);
    let world = common::world(options.clone()).expect("valid World");
    let found = patch(8).into_iter().find_map(|id| {
        let region = world.terrain().region(id);
        region.edges.iter().find_map(|edge| {
            let n = edge.neighbor?;
            edge.polyline.windows(2).find_map(|pair| {
                let p = (pair[0] + pair[1]) / 2.0;
                [p + DVec2::X, p - DVec2::X, p + DVec2::Y, p - DVec2::Y]
                    .into_iter()
                    .find(|&q| {
                        let (owner, named) = (world.region_at(q), world.pin_region_at(q));
                        owner != named && [id, n].contains(&owner) && [id, n].contains(&named)
                    })
            })
        })
    });
    let p = found.expect("some point lies in a warp lobe");
    let (owner, named) = (world.region_at(p), world.pin_region_at(p));

    // The land there belongs to `owner`, and the pin goes to `named`.
    assert_eq!(world.biome_at(p).region, owner);
    let pinned = common::world(WorldOptions {
        pins: vec![BiomePin::at(p, "mountains")],
        ..options
    })
    .expect("valid World");
    assert!(pinned.biome(named).pinned);
    assert!(!pinned.biome(owner).pinned);
}

#[test]
fn land_joins_across_straight_and_warped_borders() {
    let seed = 12;
    let world = common::world(weighted(seed)).expect("valid World");
    let mut checked = [false, false];
    for id in patch(6) {
        let region = world.terrain().region(id);
        for edge in &region.edges {
            let n = edge.neighbor.unwrap();
            let same = world.biome(n).recipe.key == world.biome(id).recipe.key;
            if checked[usize::from(same)] {
                continue;
            }
            checked[usize::from(same)] = true;
            for pair in edge.polyline.windows(2) {
                for t in [0.25, 0.5, 0.75] {
                    let p = pair[0].lerp(pair[1], t);
                    let across = (pair[1] - pair[0]).perp().normalize() * 0.05;
                    let (h0, h1) = (
                        world.terrain().height(p - across),
                        world.terrain().height(p + across),
                    );
                    assert!((h0 - h1).abs() < 0.5, "same {same}: {h0} vs {h1} at {p}");
                }
            }
        }
        if checked == [true, true] {
            return;
        }
    }
    panic!("found no border of each kind: {checked:?}");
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
