//! The shipped, Valheim-sized recipes on the default world layout (2 km
//! regions, the default border warp and world elevation), stitched in a
//! patch round the origin: borders join, the recipes make no rivers, ponds
//! or roads, with rivers and roads switched back on they carry on across
//! borders, and relief stays within about 500 m.

mod builtin;

mod patch;

use glam::DVec2;
use patch::Patch;
use procgena_terrain::{
    FeatureKind, FeatureLine, HeightField, RegionCorner, RegionId, Terrain, TerrainOptions,
    TerrainRecipe, WorldTerrainOptions,
};

/// The world seeds tried.
const SEEDS: [u32; 3] = [1, 2, 3];

/// The shipped recipe for `region`, picked by a hash of its id.
fn mixed_recipe(region: RegionId) -> &'static TerrainRecipe {
    let recipes = builtin::recipes();
    let hash = region.0.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    &recipes[hash as usize % recipes.len()]
}

/// The default layout seeded with `seed`, with each region's settings from
/// `terrain`.
fn patch(seed: u32, terrain: impl Fn(RegionId) -> TerrainOptions) -> Patch {
    let options = WorldTerrainOptions {
        seed,
        ..WorldTerrainOptions::default()
    };
    Patch::new(&options, terrain)
}

/// A patch seeded with `seed`, each region with a shipped recipe.
fn mixed(seed: u32) -> Patch {
    patch(seed, |region| mixed_recipe(region).terrain.clone())
}

/// Borders meet at exactly the same height, with no step just off them on
/// either side; the slope may crease across them.
#[test]
fn borders_join_exactly_in_height() {
    for seed in SEEDS {
        let patch = mixed(seed);
        let mut edges = 0;
        for &id in &patch.regions {
            let terrain = patch.terrain(id);
            for edge in &terrain.region().edges {
                let Some(neighbor) = edge.neighbor.filter(|n| id < *n) else {
                    continue;
                };
                edges += 1;
                let other = patch.terrain(neighbor);
                let (first, last) = (edge.polyline[0], *edge.polyline.last().unwrap());
                for w in edge.polyline.windows(2) {
                    let normal = (w[1] - w[0]).normalize().perp();
                    for k in 1..4 {
                        let q = w[0].lerp(w[1], f64::from(k) / 4.0);
                        if q.distance(first) < 30.0 || q.distance(last) < 30.0 {
                            continue;
                        }
                        let beside = patch.world.owner(q + normal).unwrap();
                        let (a, b) = if beside.region().id == id {
                            (terrain, other)
                        } else {
                            (other, terrain)
                        };
                        let (ha, hb) = (a.height(q), b.height(q));
                        assert_eq!(ha, hb, "seed {seed}: heights differ at {q}");
                        // At most a 5:1 slope over the first centimetre.
                        for (t, d) in [(a, normal), (b, -normal)] {
                            let off = t.height(q + d * 0.01);
                            assert!(
                                (off - ha).abs() <= 0.05,
                                "seed {seed}: the ground steps from {ha} to {off} off the border at {q}"
                            );
                        }
                    }
                }
            }
        }
        assert!(
            edges >= patch.regions.len(),
            "seed {seed}: only {edges} edges"
        );
    }
}

/// Checks that every terrain at `corner` reaches the same height there,
/// and that the ground has no step on a small ring round it.
fn assert_corner_meets(patch: &Patch, corner: &RegionCorner, label: &str) {
    let heights: Vec<f32> = corner
        .incident
        .iter()
        .map(|&r| patch.terrain(r).height(corner.position))
        .collect();
    for h in &heights {
        assert!(
            (h - heights[0]).abs() < 1e-3,
            "{label}: corner heights at {}: {heights:?}",
            corner.position
        );
    }
    let ring: Vec<f32> = (0..=360)
        .map(|k| {
            let round = DVec2::from_angle(f64::from(k).to_radians()) * 0.5;
            patch.world.height(corner.position + round)
        })
        .collect();
    for w in ring.windows(2) {
        assert!(
            (w[1] - w[0]).abs() < 0.05,
            "{label}: jump near the corner at {}: {} to {}",
            corner.position,
            w[0],
            w[1]
        );
    }
}

#[test]
fn corners_meet() {
    for seed in SEEDS {
        let patch = mixed(seed);
        let corners = &patch.centre().region().corners;
        assert!(corners.len() >= 3);
        for corner in corners {
            assert!(corner.incident.len() >= 3);
            assert_corner_meets(&patch, corner, &format!("seed {seed}"));
        }
    }
}

/// The point of `line` outside its own region, if the line crosses the
/// border: a crossing piece runs from inside one region into the next.
fn outside_point(terrain: &Terrain, line: &FeatureLine) -> Option<DVec2> {
    let inside = |p: DVec2| terrain.region().boundary.contains(p);
    if !line.points.iter().any(|&p| inside(p)) {
        return None;
    }
    line.points.iter().copied().find(|&p| !inside(p))
}

#[test]
fn the_recipes_make_no_rivers_ponds_or_roads() {
    for seed in SEEDS {
        for terrain in mixed(seed).world.terrains() {
            let id = terrain.region().id;
            assert!(terrain.rivers().is_empty(), "seed {seed}: rivers in {id:?}");
            assert!(terrain.ponds().is_empty(), "seed {seed}: ponds in {id:?}");
            assert!(terrain.roads().is_empty(), "seed {seed}: roads in {id:?}");
        }
    }
}

#[test]
fn rivers_and_roads_carry_on_across_borders() {
    // Every piece crossing a border is carved the same by the terrain on
    // the other side.
    let (mut rivers, mut roads, mut crossings) = (0, 0, 0);
    for seed in SEEDS {
        let patch = patch(seed, |region| {
            procgena_terrain::fixtures::with_features(mixed_recipe(region))
        });
        for terrain in patch.world.terrains() {
            rivers += terrain.rivers().len();
            roads += terrain.roads().len();
            for line in terrain.rivers().iter().chain(terrain.roads()) {
                let Some(outside) = outside_point(terrain, line) else {
                    continue;
                };
                crossings += 1;
                let across = patch.world.owner(outside).expect("a neighbour");
                assert_ne!(
                    across.region().id,
                    terrain.region().id,
                    "seed {seed}: no neighbour at {outside}"
                );
                let lines = match line.kind {
                    FeatureKind::River => across.rivers(),
                    _ => across.roads(),
                };
                let mut reversed = line.points.clone();
                reversed.reverse();
                let same = lines
                    .iter()
                    .any(|other| other.points == line.points || other.points == reversed);
                assert!(
                    same,
                    "seed {seed}: the {:?} crossing at {outside} has no match across the border",
                    line.kind
                );
            }
        }
    }
    assert!(rivers > 0 && roads > 0, "{rivers} rivers and {roads} roads");
    assert!(crossings > 0, "nothing crossed a border");
}

/// The relief of each region of `patch`: the highest minus the lowest
/// ground above the world elevation E, sampled every 20 m.
fn relief(patch: &Patch) -> Vec<f32> {
    patch
        .regions
        .iter()
        .map(|&id| {
            let terrain = patch.terrain(id);
            let site = patch.site(id);
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for j in -75..=75 {
                for i in -75..=75 {
                    let p = site + DVec2::new(f64::from(i), f64::from(j)) * 20.0;
                    if !terrain.region().boundary.contains(p) {
                        continue;
                    }
                    let h = terrain.height(p) - patch.elevation.height(p);
                    low = low.min(h);
                    high = high.max(h);
                }
            }
            high - low
        })
        .collect()
}

#[test]
fn relief_stays_within_about_500_m() {
    // Mountains everywhere, and the mixed world: no region's ground spans
    // more than 550 m above E. Mountains still make real mountains, more
    // than 150 m of relief in some region.
    let mountains = builtin::recipe("mountains");
    let (mut tallest, mut highest_mixed) = (0.0f32, 0.0f32);
    for seed in SEEDS {
        for (label, patch) in [
            ("mountains", patch(seed, |_| mountains.terrain.clone())),
            ("mixed", mixed(seed)),
        ] {
            let reliefs = relief(&patch);
            eprintln!("seed {seed}, {label}: relief per region {reliefs:.0?}");
            let most = reliefs.iter().copied().fold(0.0, f32::max);
            if label == "mountains" {
                tallest = tallest.max(most);
            } else {
                highest_mixed = highest_mixed.max(most);
            }
        }
    }
    assert!(
        tallest.max(highest_mixed) < 550.0,
        "{tallest} m of relief in the mountains, {highest_mixed} m in the mixed worlds"
    );
    assert!(
        tallest > 150.0,
        "the tallest mountains have only {tallest} m of relief"
    );
}
