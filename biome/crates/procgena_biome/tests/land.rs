//! Placing the Biomes of neighbouring regions together on blended ground.

use glam::{DVec2, Vec2};
use procgena_biome::{
    Algorithm, BiomeFile, BiomeRecipe, BlendedLand, EcotopePlacement, PlacementArea, PlacementInput,
};
use procgena_core::{
    ChildKey, CopyAddress, FlatGround,
    placement::{Disc, lattice::to_fixed},
};
use procgena_terrain::{ElevationOptions, Landform, RegionGraph, RegionGraphOptions, RegionKey};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod support;

const SEED: u32 = 11;

/// Pine glades and rock gardens in rows of regions, in patches of `patch`
/// metres where they meet.
fn land(patch: f32) -> BlendedLand {
    rows(["pine_glade", "rock_garden"], patch)
}

/// Two built-in Biomes in alternate rows of regions, in patches of `patch`
/// metres where they meet.
fn rows(names: [&str; 2], patch: f32) -> BlendedLand {
    let biomes = names.map(|name| {
        let mut biome = BiomeRecipe::find(&support::library(), name).unwrap().biome;
        biome.borders.patch_metres = patch;
        Arc::new(biome)
    });
    let graph = RegionGraph::new(Default::default(), SEED).unwrap();
    BlendedLand::new(
        graph,
        SEED,
        ElevationOptions::default(),
        move |key: RegionKey| Ok(biomes[key.0.y.rem_euclid(2) as usize].clone()),
    )
    .unwrap()
}

/// A point on the border between a row of pine glades and one of rock
/// gardens, near the World origin.
fn border(land: &BlendedLand) -> DVec2 {
    let kind = |z: f64| land.region_at(DVec2::new(0., z)).unwrap().0.y.rem_euclid(2);
    let (mut near, mut far) = (0., 100.);
    while kind(far) == kind(0.) {
        far += 100.;
    }
    while far - near > 0.5 {
        let middle = 0.5 * (near + far);
        if kind(middle) == kind(0.) {
            near = middle;
        } else {
            far = middle;
        }
    }
    DVec2::new(0., far.floor())
}

fn place(land: &BlendedLand, min: DVec2, max: DVec2) -> EcotopePlacement {
    let area = PlacementArea::new((min + max) * 0.5, (max - min).as_vec2());
    let placed = land
        .place(PlacementInput::new(&FlatGround, area, 0))
        .unwrap();

    // Every copy stands exactly over its footprint.
    for copy in placed.layers().iter().flat_map(|l| l.copies()) {
        let at = copy.transform.translation;
        let centre = copy.footprint.centre.relative_to(area.centre);
        assert_eq!([at.x, at.z], centre.to_array());
    }
    placed
}

/// Every copy by its address, with its footprint and everything else about it
/// that doesn't depend on the area asked for.
type Copies = BTreeMap<CopyAddress, (Disc, Vec<u32>)>;

fn copies(placed: &EcotopePlacement) -> Copies {
    let mut map = BTreeMap::new();
    for layer in placed.layers() {
        for copy in layer.copies() {
            let slope = copy.ground_gradient;
            let ground = [copy.transform.translation.y, slope.x, slope.y, copy.radius];
            let pose = copy.transform.matrix3.to_cols_array();
            let mut rest: Vec<_> = ground.into_iter().chain(pose).map(f32::to_bits).collect();
            rest.extend([
                copy.entry.salt(),
                copy.variant,
                layer.variant_seed(&copy.entry, copy.variant),
            ]);
            assert!(map.insert(copy.address, (copy.footprint, rest)).is_none());
        }
    }
    map
}

/// Adds the copies of one more piece. No other piece may have any of them.
fn add(pieces: &mut Copies, piece: Copies) {
    for (address, copy) in piece {
        assert!(pieces.insert(address, copy).is_none(), "{address:?}");
    }
}

#[test]
fn neighbouring_biomes_share_a_border_without_overlapping() {
    // Every pair of the built-in Biomes with cover.
    share_a_border(["pine_glade", "rock_garden"]);
    share_a_border(["pine_glade", "tg_coastal_glade"]);
    share_a_border(["rock_garden", "tg_coastal_glade"]);
}

fn share_a_border(names: [&str; 2]) {
    // Let trees and boulders grow anywhere, so that both reach the border.
    let source = rows(names, 12.);
    let land = source.clone().with_biomes(move |key| {
        let mut biome = (*source.biome(key)?).clone();
        for rule in &mut biome.ecotope_rules {
            rule.landforms.clear();
        }
        Ok(Arc::new(biome))
    });
    let border = border(&land);
    let placed = place(&land, border - 32., border + 32.);

    // Rules from both Biomes have copies, each in a region of its own Biome.
    let mut seen = BTreeSet::new();
    for layer in placed.layers().iter().filter(|l| !l.copies().is_empty()) {
        let key = RegionKey::from_id(layer.prefix.region);
        let biome = land.biome(key).unwrap();
        let rule = biome
            .ecotope_rules
            .iter()
            .find(|r| r.key.salt() == layer.prefix.ecotope)
            .expect("a layer of the region's own Biome");
        assert!(rule.ecotope.layers.contains_key(layer.key()));
        seen.insert(key);
    }
    let row = |region| RegionKey::from_id(region).0.y.rem_euclid(2);
    assert!(seen.len() >= 2, "{names:?}: only {seen:?}");

    // No solid copy stands in an earlier layer's footprint or clearance,
    // whichever Biome either comes from.
    let solid: Vec<_> = placed
        .layers()
        .iter()
        .filter(|l| l.settings.algorithm == Algorithm::Points && !l.copies().is_empty())
        .collect();
    let mut pairs = 0;
    for (i, later) in solid.iter().enumerate() {
        let clearance = to_fixed(later.settings.clearance.into());
        for earlier in &solid[..i] {
            pairs += usize::from(row(earlier.prefix.region) != row(later.prefix.region));
            for b in later.copies() {
                let body = Disc {
                    radius: b.footprint.radius - clearance,
                    ..b.footprint
                };
                for a in earlier.copies() {
                    assert!(
                        !a.footprint.overlaps(&body),
                        "{:?} in {:?}",
                        body,
                        a.footprint
                    );
                }
            }
        }
    }
    assert!(pairs > 0, "{names:?}: solid copies of one Biome only");
}

/// A spot within a few metres of three regions, less than 2 km from the World
/// origin along each axis.
fn junction(land: &BlendedLand) -> DVec2 {
    // Look for a square whose corners lie in three regions, then for a
    // smaller one around it.
    let search = |centre: DVec2, half: i32, step: f64| {
        let corner = |x: i32, z: i32| {
            let at = centre + DVec2::new(x.into(), z.into()) * step;
            land.region_at(at).unwrap()
        };
        (-half..half)
            .flat_map(|z| (-half..half).map(move |x| (x, z)))
            .find(|&(x, z)| {
                let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
                let regions: BTreeSet<_> = corners.map(|(x, z)| corner(x, z)).into();
                regions.len() >= 3
            })
            .map(|(x, z)| centre + (DVec2::new(x.into(), z.into()) + 0.5) * step)
    };
    let coarse = search(DVec2::ZERO, 62, 32.).unwrap();
    search(coarse, 24, 4.).unwrap().floor()
}

#[test]
fn a_blended_land_places_the_same_copies_whatever_the_request() {
    let land = land(12.);
    let min = border(&land) - DVec2::new(20., 24.);
    assert_same_whatever_the_request(&land, min, 2);
}

#[test]
fn three_regions_of_one_biome_place_the_same_copies_whatever_the_request() {
    // Solid footprints of equal priority in every region, all contesting the
    // same ground.
    let source = land(12.);
    let stones = source.biome(RegionKey(glam::IVec2::new(0, 1))).unwrap();
    let mut stones = (*stones).clone();
    for rule in &mut stones.ecotope_rules {
        rule.landforms.clear();
        for layer in rule.ecotope.layers.values_mut() {
            if layer.algorithm == Algorithm::Points {
                layer.clearance = 0.25;
                for entry in layer.entries.values_mut() {
                    entry.placement.radius = 0.4;
                }
            }
        }
    }
    let stones = Arc::new(stones);
    let land = source.with_biomes(move |_| Ok(stones.clone()));
    let junction = junction(&land);
    let whole = assert_same_whatever_the_request(&land, junction - DVec2::new(35., 30.), 3);

    // No two solid copies overlap, whichever regions they stand in. Those of
    // different layers also leave the clearance between them.
    let solid: Vec<_> = whole.iter().filter(|(_, c)| c.0.radius > 0).collect();
    assert!(solid.len() > 100);
    let bare = |disc: &Disc| Disc {
        radius: disc.radius - 64,
        ..*disc
    };
    for (i, (a, (disc, _))) in solid.iter().enumerate() {
        for (b, (other, _)) in &solid[..i] {
            let disc = if a.prefix() == b.prefix() {
                bare(disc)
            } else {
                *disc
            };
            assert!(!disc.overlaps(&bare(other)), "{a:?} {b:?}");
        }
    }
}

#[test]
fn sharing_ground_between_requests_changes_no_copy() {
    // Place areas across a border where the two Biomes blend landforms over
    // different distances.
    let land = land(24.);
    let shared = land.clone().with_shared_ground();
    let corner = border(&land) - DVec2::splat(90.);
    let areas: Vec<_> = (0..16)
        .map(|i| {
            let min = corner + 45. * DVec2::new(f64::from(i % 4), f64::from(i / 4));
            (min, min + 45.)
        })
        .collect();
    let copies = |land: &BlendedLand, (min, max): (DVec2, DVec2)| copies(&place(land, min, max));
    let expected: Vec<_> = areas.iter().map(|&a| copies(&land, a)).collect();
    assert!(expected.iter().flatten().count() > 1000);

    // Run neighbouring requests concurrently, then repeat with the cache
    // populated. Both runs must match placement without sharing.
    for _ in 0..2 {
        std::thread::scope(|scope| {
            for (i, &area) in areas.iter().enumerate() {
                let (shared, expected) = (&shared, &expected);
                scope.spawn(move || assert!(copies(shared, area) == expected[i], "area {i}"));
            }
        });
    }

    // This strip is too long to keep one grid for all its tiles. Keep only
    // point layers because the cover layers would exceed the candidate limit.
    let source = land.clone();
    let solid = land.with_biomes(move |key| {
        let mut biome = (*source.biome(key)?).clone();
        for rule in &mut biome.ecotope_rules {
            let layers = &mut rule.ecotope.layers;
            layers.retain(|_, layer| layer.algorithm == Algorithm::Points);
        }
        Ok(Arc::new(biome))
    });
    let strip = (corner, corner + DVec2::new(760., 16.));
    let expected = copies(&solid, strip);
    assert!(!expected.is_empty());
    assert!(copies(&solid.with_shared_ground(), strip) == expected);

    // After changing Biomes, check that the same area uses densities from the
    // new ground.
    let hills = BiomeRecipe::find(&support::library(), "tg_coastal_glade").unwrap();
    let hills = Arc::new(hills.biome);
    let others = move |_| Ok(hills.clone());
    let moved = shared.with_biomes(others.clone()).with_shared_ground();
    let expected = copies(&land.with_biomes(others), areas[5]);
    assert!(copies(&moved, areas[5]) == expected);
}

#[test]
fn a_bare_region_still_sees_the_wide_copies_of_its_neighbour() {
    // Stones on wide cells in one row and nothing in the other, with straight
    // borders that hardly mix.
    let source = land(12.);
    let mut options = RegionGraphOptions::default();
    options.warp.amplitude = 0.;
    let graph = RegionGraph::new(options, SEED).unwrap();
    let elevation = ElevationOptions::default();
    let land = BlendedLand::new(graph, SEED, elevation, move |key| {
        let mut biome = (*source.biome(key)?).clone();
        biome.borders.blend_metres = 1.;
        if key.0.y.rem_euclid(2) == 0 {
            biome.ecotope_rules.clear();
        }
        biome
            .ecotope_rules
            .retain(|rule| rule.key.as_str() == "stones");
        for rule in &mut biome.ecotope_rules {
            rule.landforms.clear();
            for layer in rule.ecotope.layers.values_mut() {
                layer.cell = 32.;
                for entry in layer.entries.values_mut() {
                    entry.placement.density = 0.0009;
                    entry.placement.clustering = 0.;
                }
            }
        }
        Ok(Arc::new(biome))
    })
    .unwrap();

    // Small requests along the border, which own the corners of cells whose
    // stones can stand well outside them.
    let size = DVec2::new(256., 96.);
    let min = border(&land) - size * 0.5;
    let whole = copies(&place(&land, min, min + size));
    let mut pieces = BTreeMap::new();
    let mut unseen = 0;
    for (x, z) in (0..12).flat_map(|z| (0..32).map(move |x| (x, z))) {
        let first = min + 8. * DVec2::new(x.into(), z.into());
        let piece = copies(&place(&land, first, first + 8.));
        let near = land.regions_near(first + 4., 32_f64.sqrt()).unwrap();
        let known = |a: &CopyAddress| near.contains(&RegionKey::from_id(a.prefix().region));
        unseen += piece.keys().filter(|a| !known(a)).count();
        add(&mut pieces, piece);
    }
    assert!(unseen > 0, "of {}", whole.len());
    assert_eq!(pieces, whole);
}

#[test]
fn a_mask_that_allows_everything_changes_nothing() {
    // With a mask the host settles the footprints of one priority after
    // another. Without one the GPU does all of it.
    let crowd = |tied: bool| {
        let source = land(12.);
        source.clone().with_biomes(move |key| {
            // Grow everything on the same ground. When `tied`, the stones and
            // trees grow four times over, so that they compete with others of
            // the same priority, close enough together for chains of them to
            // overlap.
            let mut biome = (*source.biome(key)?).clone();
            let mut rules = std::mem::take(&mut biome.ecotope_rules);
            for rule in &mut rules {
                rule.landforms.clear();
                let layers = rule.ecotope.layers.values_mut().filter(|_| tied);
                for layer in layers.filter(|l| l.algorithm == Algorithm::Points) {
                    layer.clearance += 1.;
                }
            }
            biome.ecotope_rules = rules.clone();
            for i in 1..if tied { 4 } else { 1 } {
                for mut rule in rules.iter().cloned() {
                    let layers = &mut rule.ecotope.layers;
                    layers.retain(|_, l| l.algorithm == Algorithm::Points);
                    if !layers.is_empty() {
                        rule.key = ChildKey::new(format!("{}_{i}", rule.key)).unwrap();
                        biome.ecotope_rules.push(rule);
                    }
                }
            }
            Ok(Arc::new(biome))
        })
    };
    let solid = |placed: &EcotopePlacement| {
        let layers = placed.layers().iter();
        layers
            .filter(|l| l.settings.algorithm == Algorithm::Points)
            .map(|l| l.copies().len())
            .collect::<Vec<_>>()
    };
    for land in [crowd(false), crowd(true)] {
        let centre = border(&land);
        let area = PlacementArea::new(centre, Vec2::splat(64.));
        let input = PlacementInput::new(&FlatGround, area, 0);
        let placed = place(&land, centre - 32., centre + 32.);
        let masked = land.place(input.with_mask(&|_: DVec2| 1.)).unwrap();
        assert!(solid(&placed).iter().filter(|&&n| n > 0).count() > 1);
        assert_eq!(solid(&placed), solid(&masked));
        assert_eq!(copies(&placed), copies(&masked));
    }
}

#[test]
fn copies_stand_over_their_footprints_wherever_the_area_is_centred() {
    // `place` checks each copy. No fixed-point position is at a tenth.
    let land = land(12.);
    let min = border(&land) + DVec2::new(0.1, -20.3);
    let placed = place(&land, min, min + 40.);
    assert!(placed.layers().iter().any(|l| !l.copies().is_empty()));
}

#[test]
fn wide_cells_can_follow_a_narrow_landform_blend() {
    // Landforms that blend over 25 cm, under stones on 4 m cells.
    let source = land(12.);
    let land = source.clone().with_biomes(move |key| {
        let mut biome = (*source.biome(key)?).clone();
        for rule in &mut biome.ecotope_rules {
            rule.blend_metres = 0.25;
            rule.landforms = Landform::ALL.into_iter().collect();
            rule.landforms.retain(|&f| f != Landform::Cliff);
            for layer in rule.ecotope.layers.values_mut() {
                if layer.algorithm == Algorithm::Points {
                    layer.cell = 4.;
                    let share = 1. / 16. / layer.entries.len() as f32;
                    for entry in layer.entries.values_mut() {
                        (entry.placement.density, entry.placement.spacing) = (share, 4.);
                        (entry.placement.radius, entry.placement.clustering) = (0., 0.);
                    }
                }
            }
        }
        Ok(Arc::new(biome))
    });
    let min = border(&land) - 16.;
    let placed = place(&land, min, min + 32.);
    let stones = placed
        .layers()
        .iter()
        .filter(|l| l.settings.algorithm == Algorithm::Points)
        .map(|l| l.copies().len())
        .sum::<usize>();
    assert!(stones > 0);

    // The halves work out their nodes over smaller grids.
    let whole = copies(&placed);
    let mut pieces = Copies::new();
    for x in [0., 16.] {
        let first = min + DVec2::new(x, 0.);
        add(
            &mut pieces,
            copies(&place(&land, first, first + DVec2::new(16., 32.))),
        );
    }
    assert_eq!(pieces, whole);
}

#[test]
fn an_impossible_area_or_endless_dependencies_fail_at_once() {
    let source = land(12.);
    let place = |land: &BlendedLand, size: f32| {
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(size));
        land.place(PlacementInput::new(&FlatGround, area, 0))
    };
    for size in [f32::NAN, f32::INFINITY, 0., 1e9] {
        assert!(place(&source, size).is_err(), "{size}");
    }

    // Borders that wander over thousands of regions.
    let mut options = RegionGraphOptions::default();
    options.warp.amplitude = 1e7;
    options.warp.wavelength = 1e8;
    let graph = RegionGraph::new(options, SEED).unwrap();
    let biomes = source.clone();
    let wild = BlendedLand::new(graph, SEED, ElevationOptions::default(), move |key| {
        biomes.biome(key)
    })
    .unwrap();
    let error = place(&wild, 16.).unwrap_err().to_string();
    assert!(error.contains("Too many regions"), "{error}");
    assert!(source.regions_near(DVec2::ZERO, f64::NAN).is_err());

    // Every region brings a layer of its own priority with wide spacing.
    let land = source.clone().with_biomes(move |key| {
        let mut biome = (*source.biome(key)?).clone();
        for (i, rule) in (0..).zip(&mut biome.ecotope_rules) {
            for (j, layer) in (0..).zip(rule.ecotope.layers.values_mut()) {
                if layer.algorithm == Algorithm::Points {
                    layer.priority = key.id().0 as u32 ^ (i * 16 + j) << 16;
                    for entry in layer.entries.values_mut() {
                        entry.placement.spacing = 64.;
                    }
                }
            }
        }
        Ok(Arc::new(biome))
    });
    let error = place(&land, 16.).unwrap_err().to_string();
    assert!(error.contains("depend on copies"), "{error}");
}

/// Checks that a 64 m square from `min`, in which at least `regions` regions
/// have copies, has the same ones placed whole and in uneven pieces. Returns
/// them.
fn assert_same_whatever_the_request(land: &BlendedLand, min: DVec2, regions: usize) -> Copies {
    let whole = copies(&place(land, min, min + 64.));
    let seen: BTreeSet<_> = whole.keys().map(|a| a.prefix().region).collect();
    assert!(whole.len() > 500 && seen.len() >= regions, "{seen:?}");

    // Uneven cuts give every piece its own size, centre and halo.
    let (xs, zs) = ([0., 18.5, 37.25, 64.], [0., 27.75, 64.]);
    let mut pieces = BTreeMap::new();
    for x in xs.windows(2) {
        for z in zs.windows(2) {
            let corners = [DVec2::new(x[0], z[0]), DVec2::new(x[1], z[1])];
            let piece = place(land, min + corners[0], min + corners[1]);
            add(&mut pieces, copies(&piece));
        }
    }
    let missing = whole.keys().filter(|k| !pieces.contains_key(k)).count();
    let extra = pieces.keys().filter(|k| !whole.contains_key(k)).count();
    let changed = whole
        .iter()
        .filter(|(k, v)| pieces.get(k).is_some_and(|other| other != *v))
        .count();
    assert_eq!((missing, extra, changed), (0, 0, 0), "of {}", whole.len());
    whole
}

#[test]
fn only_a_regions_own_biome_grows_away_from_its_borders() {
    let land = land(40.);
    // Halfway across a region along z lies far from both rows beside it.
    let home = border(&land) - DVec2::new(0., 850.);
    let key = land.region_at(home).unwrap();
    let placed = place(&land, home - 16., home + 16.);
    let mut count = 0;
    for layer in placed.layers() {
        assert!(layer.copies().is_empty() || layer.prefix.region == key.id());
        count += layer.copies().len();
    }
    assert!(count > 50, "{count}");
}

#[test]
fn a_biome_without_cover_leaves_bare_patches() {
    let full = land(12.);
    let border = border(&full);
    // Keep the ground and borders, but let nothing grow in odd rows.
    let source = full.clone();
    let one_kind = full.with_biomes(move |key| {
        let mut biome = (*source.biome(key)?).clone();
        if key.0.y.rem_euclid(2) == 1 {
            biome.ecotope_rules.clear();
        }
        Ok(Arc::new(biome))
    });
    let all = copies(&place(&full, border - 24., border + 24.));
    let some = copies(&place(&one_kind, border - 24., border + 24.));
    let odd = |a: &CopyAddress| RegionKey::from_id(a.prefix().region).0.y.rem_euclid(2) == 1;
    assert!(all.keys().any(odd) && !some.keys().any(odd));
    assert!(!some.is_empty());
}

#[test]
fn a_biome_file_sets_how_its_borders_mix() {
    let library = support::library();
    let read = |borders: &str| {
        let text = format!("biome:\n  terrain: plains\n{borders}");
        library.read::<BiomeFile>("test", &text)
    };
    let file = read("  borders: {blend_metres: 120, patch_metres: 25}\n").unwrap();
    let borders = file.options.resolve().unwrap().borders;
    assert_eq!(
        Vec2::new(borders.blend_metres, borders.patch_metres),
        Vec2::new(120., 25.)
    );
    assert_eq!(
        read("").unwrap().options.resolve().unwrap().borders,
        Default::default()
    );
    for bad in [
        "blend_metres: 0",
        "patch_metres: 1001",
        "blend_metres: .nan",
        "width: 3",
    ] {
        assert!(read(&format!("  borders: {{{bad}}}\n")).is_err(), "{bad}");
    }
}
