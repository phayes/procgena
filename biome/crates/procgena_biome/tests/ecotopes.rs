use glam::{DVec2, Vec2, Vec3};
use procgena_biome::{
    Asset, AssetOptions, Ecotope, EcotopePlacement, EcotopeRecipe, PlacedLayer, PlacementArea,
    PlacementInput, PoolSizes, place_layers,
};
use procgena_core::{ChildKey, FlatGround, Ground, RegionId, SpecimenId, WorldSeeds};
use std::collections::{BTreeMap, BTreeSet};

mod support;
use support::{asset, library};

fn load(text: &str) -> Ecotope {
    support::ecotope(text)
}
fn patch() -> PlacementInput<'static> {
    PlacementInput::new(
        &FlatGround,
        PlacementArea::new(DVec2::ZERO, Vec2::splat(24.)),
        11,
    )
}
fn key(k: &str) -> ChildKey {
    ChildKey::new(k).unwrap()
}

#[test]
fn catalogue_round_trips_and_places_all_families() {
    let mut kinds = std::collections::BTreeSet::new();
    for p in support::builtin_ecotopes() {
        let text = p.to_file(None);
        assert!(!text.contains("scatters:"));
        assert_eq!(load(&text), p.ecotope);
        let mut input = patch();
        input.seeds.world = p.ecotope.default_seed;
        let result = p.ecotope.place(&input).unwrap();
        assert!(!result.layers().is_empty());
        assert!(
            result.layers().iter().any(|l| !l.copies().is_empty()),
            "{}",
            p.key
        );
        for layer in result.layers() {
            for c in layer.copies() {
                kinds.insert(layer.asset(c).kind());
            }
        }
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["deadwood", "flora", "mushroom", "plant", "stone"]
    );
}

#[test]
fn placed_plants_are_modelled() {
    // At full detail, trees and shrubs are drawn without flat cards if they use sprigs, and
    // ferns and other small plants if they are modelled up close.
    let mut plants = 0;
    for recipe in support::builtin_ecotopes() {
        for layer in recipe.ecotope.layers.values() {
            for entry in layer.entries.values() {
                let AssetOptions::Flora(options) = entry.asset.options() else {
                    continue;
                };
                let plant = &options.recipe;
                let sprigs = procgena_flora::has_sprigs(&plant.species);
                let detail = if sprigs { "sprigs" } else { "closeup" };
                assert_eq!(plant.detail, detail, "{}: {}", recipe.key, plant.species);
                plants += 1;
            }
        }
    }
    assert!(plants > 0);
}

#[test]
fn replacing_oak_changes_only_the_specimen() {
    let original = support::builtin_ecotope("oak_woodland")
        .ecotope
        .place(&patch())
        .unwrap();
    let mut edited = support::builtin_ecotope("oak_woodland").ecotope.clone();
    let canopy = edited.layers.get_mut(&key("canopy")).unwrap();
    canopy.entries.get_mut(&key("oaks")).unwrap().asset = asset("flora", "tg_bigleaf_maple".into());
    let changed = edited.place(&patch()).unwrap();
    let before = &original.layers()[0];
    let after = &changed.layers()[0];
    // Includes addresses, positions, entry selection, slot and exclusion radius.
    assert_eq!(before.copies(), after.copies());
    let oak = key("oaks");
    let sample = after.copies().iter().find(|c| c.entry == oak).unwrap();
    assert!(after.asset(sample).is_tree());
    assert!(!after.settings.entries[&key("shrubs")].asset.is_tree());
    let id = |layer: &PlacedLayer, slot| {
        let AssetOptions::Flora(tree) = layer.settings.entries[&oak].asset.options() else {
            panic!("expected a tree")
        };
        tree.specimen_id(layer.base_seed(), slot)
    };
    // The maple in a slot is a new specimen, but has the seed the oak had.
    assert_ne!(id(before, 0), id(after, 0));
    assert_eq!(id(before, 0).seed(), id(after, 0).seed());
    assert_ne!(id(after, 0).seed(), id(after, 1).seed());
    assert!(library().read::<EcotopeRecipe>("bad", "ecotope:\n  layers:\n    floor:\n      algorithm: cover\n      priority: 1\n      entries:\n        oaks: { flora: tg_english_oak, density: 1 }").unwrap_err().to_string().contains("cover requires plants"));
}

#[test]
fn edits_and_removals_survive_inheritance() {
    let base = support::builtin_ecotope("pine_forest_floor");
    let mut edited = (*base).clone();
    edited.ecotope.layers.remove(&key("logs"));
    let trees = &mut edited
        .ecotope
        .layers
        .get_mut(&key("pines"))
        .unwrap()
        .entries;
    trees.remove(&key("pine_large"));
    trees.get_mut(&key("pine_small")).unwrap().placement.density = 0.5;
    let restored = load(&edited.to_file(Some(&base)));
    assert_eq!(restored.layers.len(), 5);
    assert!(
        !restored.layers[&key("pines")]
            .entries
            .contains_key(&key("pine_large"))
    );
    assert_eq!(
        restored.layers[&key("pines")].entries[&key("pine_small")]
            .placement
            .density,
        0.5
    );
}

const MIX: &str = r#"
ecotope:
  layers:
    mixed:
      algorithm: points
      priority: 800
      placement_level: 2
      cell: 1
      entries:
        a: { flora: tg_scots_pine, density: 0.5 }
        b: { stone: river_stone, density: 0.5 }
"#;
#[test]
fn occupancy_does_not_lose_cells_when_entries_compete() {
    let mut eco = load(MIX);
    let result = eco.place(&patch()).unwrap();
    let copies = result.layers()[0].copies();
    assert_eq!(copies.len(), 24 * 24);
    let trees = copies.iter().filter(|c| c.entry.as_str() == "a").count();
    assert!((220..360).contains(&trees));
    eco.layers
        .get_mut(&key("mixed"))
        .unwrap()
        .entries
        .get_mut(&key("a"))
        .unwrap()
        .asset = asset("flora", "tg_english_oak_full".into());
    assert_eq!(eco.place(&patch()).unwrap().layers()[0].copies(), copies);
    let empty = |_: DVec2| 0.;
    assert!(
        eco.place(&patch().with_mask(&empty)).unwrap().layers()[0]
            .copies()
            .is_empty()
    );
}

#[test]
fn priority_and_footprints_cross_region_boundaries() {
    let a = load(&MIX.replace("density: 0.5", "density: 0.125, radius: 0.42"));
    let mut left = patch();
    left.prefix.region = RegionId(17);
    let mut right = patch();
    right.seeds = WorldSeeds::new(100, 0);
    right.prefix.region = RegionId(11);
    let surface = |level| (level == 2).then_some(&FlatGround as &dyn Ground);
    let forward = place_layers(&[(&a, left), (&a, right)], surface).unwrap();
    let reverse = place_layers(&[(&a, right), (&a, left)], surface).unwrap();
    assert_eq!(forward.layers()[0].prefix.region, RegionId(11));
    for (l, r) in forward.layers().iter().zip(reverse.layers()) {
        assert!(!l.copies().is_empty());
        assert_eq!(l.copies(), r.copies());
    }
    let second = forward.layers()[1].copies();
    assert!(second.len() < a.place(&left).unwrap().layers()[0].copies().len());
    for c in forward.layers()[0].copies() {
        for other in second {
            let delta = c.transform.translation - other.transform.translation;
            assert!(delta.length() >= 0.835);
        }
    }
    assert!(place_layers(&[(&a, left)], |_| None).is_err());
}

#[test]
fn splitting_a_forest_into_tiles_preserves_addresses_positions_and_entries() {
    let eco = &support::builtin_ecotope("pine_forest_floor").ecotope;
    let placed = |x, width| {
        let mut input = patch();
        input.area = PlacementArea::new(DVec2::new(x, 0.), Vec2::new(width, 24.));
        let mut map = BTreeMap::new();
        for layer in eco.place(&input).unwrap().layers() {
            for c in layer.copies() {
                let p = Vec3::from(c.transform.translation) + Vec3::X * x as f32;
                assert!(map.insert(c.address, (p, c.entry.clone())).is_none());
            }
        }
        map
    };
    let mut both = placed(-6., 12.);
    let right = placed(6., 12.);
    assert!(both.len() > 50 && right.len() > 50);
    assert!(right.keys().all(|id| !both.contains_key(id)));
    both.extend(right);
    assert_eq!(both, placed(0., 24.));
}

#[test]
fn malformed_entries_and_ambiguous_orders_are_rejected() {
    for bad in [
        MIX.replace("tg_scots_pine", "nosuch"),
        MIX.replace(
            "flora: tg_scots_pine",
            "flora: tg_scots_pine, stone: boulder",
        ),
        MIX.replace("density: 0.5", "density: 1.2"),
        MIX.replace("algorithm: points", "algorithm: cover"),
        MIX.replace("density: 0.5", "density: -1"),
        MIX.replace("a: {", "bad-key: {"),
        MIX.replace(
            "mixed:",
            "extra: { priority: 800, algorithm: points, entries: {} }\n    mixed:",
        ),
    ] {
        assert!(
            library().read::<EcotopeRecipe>("bad", &bad).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_recipe_named_without_a_library_is_refused() {
    let error = EcotopeRecipe::from_yaml("bare", MIX)
        .unwrap_err()
        .to_string();
    assert!(error.contains("layers.mixed.entries.a"), "{error}");
    assert!(error.contains("flora recipe \"tg_scots_pine\""), "{error}");
    assert!(
        error.contains("Library::read or Library::resolve"),
        "{error}"
    );

    // So is a map of changes with a base.
    let based = MIX.replace(
        "flora: tg_scots_pine",
        "flora: { base: tg_scots_pine, game_level: game }",
    );
    let error = EcotopeRecipe::from_yaml("based", &based)
        .unwrap_err()
        .to_string();
    assert!(error.contains("flora recipe \"tg_scots_pine\""), "{error}");
    assert!(
        Asset::new("stone", "boulder".into())
            .unwrap_err()
            .contains("stone recipe \"boulder\"")
    );
}

#[test]
fn per_layer_ground_and_slope_limit() {
    let eco = load(&MIX.replace("density: 0.5", "density: 0.5, max_slope: 20"));
    let ramp = |p: DVec2| p.x as f32;
    let steep = place_layers(&[(&eco, patch())], |level| {
        (level == 2).then_some(&ramp as &dyn Ground)
    })
    .unwrap();
    assert!(steep.layers()[0].copies().is_empty());
    let high = |_: DVec2| 13.0f32;
    let flat = place_layers(&[(&eco, patch())], |level| {
        (level == 2).then_some(&high as &dyn Ground)
    })
    .unwrap();
    assert_eq!(flat.layers()[0].copies()[0].transform.translation.y, 13.);
}

#[test]
fn biome_rules_share_a_gradual_border_and_respect_terrain_tags() {
    use procgena_biome::{BiomeRecipe, CoverageAgreement, EcotopeRule, place_coverage};
    use procgena_terrain::{Flags, Labels, Landform};
    let mut biome = BiomeRecipe::find(&library(), "plains").unwrap().biome;
    for (name, width) in [("west", 2.), ("east", 8.)] {
        biome.ecotope_rules.push(EcotopeRule {
            key: key(name),
            ecotope: load(MIX),
            landforms: vec![Landform::Plain],
            required: Flags::WET,
            excluded: Flags::ROAD,
            weight: 1.,
            blend_metres: width,
        });
    }
    let mut offers: Vec<_> = biome.offers(RegionId(8)).collect();
    let edge = CoverageAgreement::negotiate(offers[0], offers[1]).unwrap();
    assert_eq!(
        CoverageAgreement::negotiate(offers[1], offers[0]).unwrap(),
        edge
    );
    assert_eq!(edge.share(-8.), 0.);
    assert_eq!(edge.share(-4.), 0.15625);
    assert_eq!(edge.share(0.), 0.5);
    assert_eq!(edge.share(4.), 0.84375);
    assert_eq!(edge.share(8.), 1.);
    let place = |offers: &[_]| {
        place_coverage(
            offers,
            patch(),
            |p| Labels {
                landform: if p.y > 8. {
                    Landform::Cliff
                } else {
                    Landform::Plain
                },
                flags: if p.y < -6. {
                    Flags::NONE
                } else if p.y < 0. {
                    Flags::WET | Flags::ROAD
                } else {
                    Flags::WET
                },
            },
            |offer, p| {
                edge.share(if offer.rule.key.as_str() == "west" {
                    -p.x
                } else {
                    p.x
                })
            },
            |_| Some(&FlatGround as &dyn Ground),
        )
        .unwrap()
    };
    let result = place(&offers);
    offers.reverse();
    let reversed = place(&offers);
    assert_eq!(result.layers().len(), 2);
    for (a, b) in result.layers().iter().zip(reversed.layers()) {
        assert_eq!(a.copies(), b.copies());
        let west = a.prefix.ecotope == key("west").salt();
        assert!(a.copies().len() >= 40);
        assert!(
            a.copies()
                .iter()
                .any(|c| c.transform.translation.x.abs() < 2.)
        );
        for c in a.copies() {
            let p = c.transform.translation;
            assert!((0.0..=8.).contains(&p.z));
            assert!(if west { p.x <= 8. } else { p.x >= -8. });
        }
    }
}

#[test]
fn canopy_slots_survive_density_edits_and_share_tree_identity() {
    let mut ecotope = support::builtin_ecotope("pine_stand").ecotope.clone();
    let placed = ecotope.place(&patch()).unwrap();
    let layer = &placed.layers()[0];
    let pines = key("young_pines");
    let entry = &layer.settings.entries[&pines];
    assert_eq!(entry.placement.density, 0.078);
    let procgena_biome::AssetOptions::Flora(tree) = entry.asset.options() else {
        panic!("expected pine")
    };
    let seeds: [u32; 4] =
        std::array::from_fn(|slot| tree.specimen_id(layer.base_seed(), slot as u32).seed());
    let mut seen = [false; 4];
    for copy in layer.copies().iter().filter(|c| c.entry == pines) {
        let slot = copy.variant as usize;
        seen[slot] = true;
        assert_eq!(layer.specimen_seed(copy.variant), seeds[slot]);
    }
    assert_eq!(seen, [true; 4]);
    let p = &mut ecotope
        .layers
        .get_mut(&key("canopy"))
        .unwrap()
        .entries
        .get_mut(&pines)
        .unwrap()
        .placement;
    p.density = 0.01;
    let edited = ecotope.place(&patch()).unwrap();
    assert_eq!(edited.layers()[0].specimen_seed(3), seeds[3]);
    for variants in [0, 33] {
        ecotope
            .layers
            .get_mut(&key("canopy"))
            .unwrap()
            .entries
            .get_mut(&pines)
            .unwrap()
            .placement
            .variants = variants;
        assert!(ecotope.validate().is_err());
    }
}

/// The ids of all the trees in `layer`, without repeats.
fn trees(layer: &PlacedLayer) -> BTreeSet<SpecimenId> {
    let copies = layer.copies().iter();
    let ids = copies.filter_map(|copy| match layer.asset(copy).options() {
        AssetOptions::Flora(tree) => Some(tree.specimen_id(layer.base_seed(), copy.variant)),
        _ => None,
    });
    ids.collect()
}

#[test]
fn a_recipe_grows_the_same_specimens_in_every_ecotope_and_world() {
    // One recipe under another layer, another entry and another budget.
    let ecotope = |layer: &str, entry: &str, variants: u32| {
        load(&format!(
            "ecotope:\n  layers:\n    {layer}:\n      algorithm: points\n      priority: 900\n      \
             cell: 2\n      entries:\n        {entry}: {{ flora: tg_scots_pine, density: 0.2, \
             variants: {variants} }}"
        ))
    };
    let grown = |ecotope: &Ecotope, seeds, region| {
        let mut input = patch();
        input.seeds = seeds;
        input.prefix.region = RegionId(region);
        let placed = ecotope.place(&input).unwrap();
        (trees(&placed.layers()[0]), placed.layers()[0].seed())
    };
    let (first, second) = (WorldSeeds::new(3, 0), WorldSeeds::new(3, 1));
    let (few, many) = (ecotope("canopy", "pines", 3), ecotope("stand", "scots", 5));
    let (here, places) = grown(&few, first, 1);
    assert_eq!(here.len(), 3);

    // Other places, but no other trees.
    for (ecotope, seeds, region) in [(&few, first, 2), (&few, second, 1)] {
        let (there, others) = grown(ecotope, seeds, region);
        assert_eq!(there, here);
        assert_ne!(others, places);
    }
    let (more, _) = grown(&many, second, 7);
    assert_eq!(more.len(), 5);
    assert!(more.is_superset(&here));

    // Another base seed has other trees and places.
    let (new, others) = grown(&few, WorldSeeds::new(4, 0), 1);
    assert!(new.is_disjoint(&here));
    assert_ne!(others, places);
    let seeds =
        |ids: &BTreeSet<SpecimenId>| ids.iter().map(|id| id.seed()).collect::<BTreeSet<_>>();
    assert!(seeds(&new).is_disjoint(&seeds(&here)));
}

/// Two layers of Scots pine and two entries of bracken, which ask for
/// different numbers of variants.
fn shared_pools(tall: u32, low: u32) -> Ecotope {
    load(&format!(
        "ecotope:
  layers:
    tall:
      algorithm: points
      priority: 900
      cell: 2
      entries:
        pines: {{ flora: tg_scots_pine, density: 0.2, variants: {tall} }}
    low:
      algorithm: points
      priority: 800
      cell: 2
      entries:
        young: {{ flora: tg_scots_pine, density: 0.2, size: [0.3, 0.5], variants: {low} }}
    cover:
      algorithm: cover
      priority: 100
      cell: 0.5
      entries:
        thick: {{ plant: mature_bracken, density: 6, variants: {tall} }}
        thin: {{ plant: mature_bracken, density: 3, variants: {low} }}"
    ))
}

/// The variants each entry's copies show.
fn shown(placed: &EcotopePlacement) -> BTreeMap<String, BTreeSet<u32>> {
    let mut shown = BTreeMap::<_, BTreeSet<_>>::new();
    for copy in placed.layers().iter().flat_map(|layer| layer.copies()) {
        let variants = shown.entry(copy.entry.to_string()).or_default();
        variants.insert(copy.variant);
    }
    shown
}

#[test]
fn entries_that_share_a_recipe_draw_from_its_whole_pool() {
    let whole = BTreeSet::from([0, 1, 2, 3, 4]);
    let placed = shared_pools(2, 5).place(&patch()).unwrap();
    let variants = shown(&placed);
    assert_eq!(variants.len(), 4);
    assert!(variants.values().all(|v| *v == whole), "{variants:?}");

    // Which entry asks for the most makes no difference.
    let swapped = shared_pools(5, 2).place(&patch()).unwrap();
    for (a, b) in placed.layers().iter().zip(swapped.layers()) {
        assert_eq!(a.copies(), b.copies());
    }

    // Placed again after an edit, layers above the edited one follow its
    // pool too.
    let before = shared_pools(2, 2).place_on_gpu(&patch(), None).unwrap();
    assert!(
        shown(&before.read().unwrap())
            .values()
            .all(|v| v.len() == 2)
    );
    let after = shared_pools(2, 5).place_on_gpu(&patch(), Some(&before));
    assert_eq!(shown(&after.unwrap().read().unwrap()), variants);
}

#[test]
fn a_shared_pool_does_not_hide_an_invalid_number_of_variants() {
    for invalid in [0, 33] {
        let mut ecotope = shared_pools(2, 5);
        let tall = ecotope.layers.get_mut(&key("tall")).unwrap();
        let pines = tall.entries.get_mut(&key("pines")).unwrap();
        pines.placement.variants = invalid;

        // The other pines ask for 5, which the invalid entry doesn't get.
        let sized = PoolSizes::of([&ecotope]).ecotope(&ecotope).into_owned();
        let pines = &sized.layers[&key("tall")].entries[&key("pines")];
        assert_eq!(pines.placement.variants, invalid);
        assert!(ecotope.place(&patch()).is_err(), "{invalid}");
        let area = patch().area;
        assert!(ecotope.place_flat(area, 11, 0).is_err(), "{invalid}");
        let on_gpu = ecotope.place_on_gpu(&patch(), None);
        assert!(on_gpu.is_err(), "{invalid}");
    }
}

#[test]
fn pool_sizes_cover_every_ecotope_in_any_order() {
    let (few, many) = (shared_pools(2, 1), shared_pools(3, 7));
    let sizes = |list: [&Ecotope; 2]| {
        let sizes = PoolSizes::of(list);
        [&few, &many].map(|ecotope| sizes.ecotope(ecotope).into_owned())
    };
    assert_eq!(sizes([&few, &many]), sizes([&many, &few]));
    for ecotope in sizes([&few, &many]) {
        let entries = ecotope.layers.values().flat_map(|l| l.entries.values());
        assert!(entries.into_iter().all(|e| e.placement.variants == 7));
    }

    // A recipe that no other entry names keeps its own number.
    let orchard = support::builtin_ecotope("orchard");
    let alone = PoolSizes::of([&few]).ecotope(&orchard.ecotope).into_owned();
    assert_eq!(alone, orchard.ecotope);
}

#[test]
fn changing_the_number_of_variants_moves_few_copies() {
    let mut ecotope = support::builtin_ecotope("pine_stand").ecotope.clone();
    let mut place = |variants| {
        for entry in ecotope
            .layers
            .values_mut()
            .flat_map(|l| l.entries.values_mut())
        {
            entry.placement.variants = variants;
        }
        ecotope.place(&patch()).unwrap()
    };
    let (few, more) = (place(6), place(8));
    let (mut kept, mut moved) = (0, 0);
    for (a, b) in few.layers().iter().zip(more.layers()) {
        assert_eq!(a.copies().len(), b.copies().len());
        for (a, b) in a.copies().iter().zip(b.copies()) {
            assert_eq!((a.address, a.transform), (b.address, b.transform));
            if b.variant < 6 {
                assert_eq!(a.variant, b.variant);
                kept += 1;
            } else {
                moved += 1;
            }
        }
    }
    // A quarter of the copies should draw one of the two new slots.
    let share = f64::from(moved) / f64::from(moved + kept);
    assert!(
        moved + kept > 40 && (0.08..0.45).contains(&share),
        "{share}"
    );
}

#[test]
fn point_entries_set_tilt_and_sink_on_a_ramp() {
    let ramp = |p: DVec2| (0.25 * p.x) as f32;
    let mut input = patch();
    input.ground = &ramp;
    let logs = support::builtin_ecotope("fallen_logs")
        .ecotope
        .place(&input)
        .unwrap();
    let log = &logs.layers()[0].copies()[0];
    let up = log.transform.transform_vector3(Vec3::Y).normalize();
    assert!(up.distance(Vec3::new(-0.25, 1., 0.).normalize()) < 0.001);

    let orchard = support::builtin_ecotope("orchard")
        .ecotope
        .place(&input)
        .unwrap();
    let mut tilted = false;
    for apple in orchard.layers()[0].copies() {
        let at = apple.transform.translation;
        assert!((at.y - at.x * 0.25 + 0.1).abs() < 0.0001);
        let y = apple.transform.transform_vector3(Vec3::Y);
        assert!((0.9199..=1.0801).contains(&y.length()));
        let angle = y.angle_between(Vec3::Y).to_degrees();
        assert!(angle < 1.01);
        tilted |= angle > 0.1;
    }
    assert!(tilted);
}

#[test]
fn cover_mixes_whole_clumps_at_the_authored_crown_densities() {
    // Four grass clumps and three bracken clumps per square metre.
    let eco = load(
        "ecotope:
  layers:
    floor:
      algorithm: cover
      priority: 1
      cell: 0.25
      entries:
        grass: { plant: meadow_grass, density: 48 }
        fronds: { plant: mature_bracken, density: 9, variants: 2 }",
    );
    let placement = eco.place(&patch()).unwrap();
    let floor = placement.get("floor").unwrap();
    for (name, expected, slots) in [("grass", 2304, 4), ("fronds", 1728, 2)] {
        let copies: Vec<_> = floor
            .copies()
            .iter()
            .filter(|c| c.entry.as_str() == name)
            .collect();
        assert!(
            copies.len().abs_diff(expected) < 180,
            "{name}: {}",
            copies.len()
        );
        assert_eq!(
            copies
                .iter()
                .map(|c| c.variant)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            slots
        );
    }
}

#[test]
fn pampas_places_one_named_tussock_per_tuft_cell() {
    let eco = &support::builtin_ecotope("pampas").ecotope;
    let layer = &eco.layers[&key("foliage")];
    let entry = &layer.entries[&key("p01_plant_1")];
    assert_eq!(entry.asset.source(), "builtin:pampas");
    assert!((entry.instance_density() - 1. / 1.8_f32.powi(2)).abs() < 0.001);
    // 20 by 20 tuft cells. The rounded crown count leaves a small
    // probability of an empty cell.
    // Put the boundaries midway between lattice corners, away from rounding.
    let area = PlacementArea::new(DVec2::splat(0.9), Vec2::splat(36.));
    let patch = eco
        .place(&PlacementInput::new(&FlatGround, area, 0))
        .unwrap();
    let count = patch.layers()[0].copies().len();
    assert!((390..=400).contains(&count), "{count} tussocks");
}
