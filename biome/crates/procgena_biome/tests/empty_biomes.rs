//! Empty Biomes: every Terrain recipe has one, and building it gives the
//! same land as building the Terrain on its own.

use glam::DVec2;
use procgena_biome::{Biome, BiomeRecipe, BiomeTerrain};
use procgena_core::library::Reference;
use procgena_terrain::{
    Boundary, Convergence, Elevation, Region, RegionId, RegionSpec, StitchedWorld, Terrain,
    TerrainGenerator, TerrainOptions,
};

mod support;

/// World seeds to build with: the recipes' default and one other.
const SEEDS: [u32; 2] = [0, 7919];

/// Side of the square test region, in metres. Large enough that every
/// recipe plans some rivers or roads.
const SIDE: f64 = 3000.0;

/// Samples per side of the height and water grid.
const GRID: usize = 61;

/// The square test region: a polygon (so rivers and roads are planned) with
/// no neighbours.
fn region() -> Region {
    Region {
        id: RegionId(1),
        boundary: Boundary::Polygon(square(DVec2::ZERO)),
        edges: Vec::new(),
        corners: Vec::new(),
    }
}

/// The corners of a `SIDE`-wide square with its lower corner at `origin`.
fn square(origin: DVec2) -> Vec<DVec2> {
    vec![
        origin,
        origin + DVec2::new(SIDE, 0.0),
        origin + DVec2::new(SIDE, SIDE),
        origin + DVec2::new(0.0, SIDE),
    ]
}

/// The Terrain built straight from the terrain crate, with `options` and
/// the World seed `world_seed`, which every Terrain in a World takes.
fn reference(options: TerrainOptions, world_seed: u32) -> Terrain {
    let options = TerrainOptions {
        default_seed: world_seed,
        ..options
    };
    TerrainGenerator::new(options)
        .expect("valid options")
        .build(region(), &[])
        .expect("region with no neighbours builds")
}

/// What one comparison covered, so tests can check it wasn't empty.
#[derive(Debug, Default)]
struct Covered {
    /// Rivers, ponds, roads and points of interest compared.
    features: usize,
    /// Grid points that had water.
    wet_points: usize,
}

/// Asserts that `a` and `b` are the same land, bit for bit: heights, water
/// levels and road tags over a grid inside `origin`'s square, and every
/// feature.
fn assert_same_land(a: &Terrain, b: &Terrain, origin: DVec2, label: &str) -> Covered {
    let mut covered = Covered::default();

    // Heights, water and road tags at every grid point.
    for i in 0..GRID {
        for j in 0..GRID {
            let step = SIDE / (GRID - 1) as f64;
            let p = origin + DVec2::new(i as f64 * step, j as f64 * step);
            assert_eq!(
                a.height(p).to_bits(),
                b.height(p).to_bits(),
                "{label}: height at {p}"
            );
            let (wa, wb) = (a.water_level(p), b.water_level(p));
            assert_eq!(
                wa.map(f32::to_bits),
                wb.map(f32::to_bits),
                "{label}: water level at {p}"
            );
            covered.wet_points += usize::from(wa.is_some());
            assert_eq!(a.road_tags(p), b.road_tags(p), "{label}: road tags at {p}");
        }
    }

    // Every feature.
    assert_eq!(a.rivers(), b.rivers(), "{label}: rivers");
    assert_eq!(a.ponds(), b.ponds(), "{label}: ponds");
    assert_eq!(a.roads(), b.roads(), "{label}: roads");
    assert_eq!(
        a.points_of_interest(),
        b.points_of_interest(),
        "{label}: points of interest"
    );
    covered.features =
        a.rivers().len() + a.ponds().len() + a.roads().len() + a.points_of_interest().len();
    covered
}

#[test]
fn every_terrain_recipe_has_an_empty_biome() {
    let library = support::library();
    for terrain in support::terrains() {
        let recipe = BiomeRecipe::find(&library, &terrain.key)
            .unwrap_or_else(|error| panic!("{} has no empty Biome: {error}", terrain.name));
        // It names the Terrain recipe, whether written with its layer or
        // not, and has its settings.
        let named = recipe
            .biome
            .terrain
            .reference
            .as_ref()
            .and_then(|r| r.as_str());
        let named = named.map(|r| Reference::parse(r).unwrap().key);
        assert_eq!(named, Some(&*terrain.key), "{}", recipe.key);
        assert_eq!(
            recipe.biome.terrain.options,
            BiomeTerrain::recipe(&terrain).options,
            "{}",
            recipe.key
        );
        assert!(recipe.biome.is_empty(), "{}", recipe.key);
        assert_eq!(recipe.default_seed, 0, "{}", recipe.key);
    }
}

#[test]
fn empty_biome_builds_the_same_land_as_its_terrain() {
    let mut features = 0;
    let mut wet_points = 0;
    let library = support::library();
    for terrain in support::terrains() {
        let recipe =
            BiomeRecipe::find(&library, &terrain.key).expect("every recipe has an empty Biome");
        for seed in SEEDS {
            let label = format!("{} seed {seed}", recipe.key);
            let built = recipe
                .biome
                .build(seed, region(), &[])
                .expect("Biome builds");
            let alone = reference(terrain.terrain.clone(), seed);
            assert_same_land(&built, &alone, DVec2::ZERO, &label);

            // The same with the recipe's rivers and roads switched on.
            let options = procgena_terrain::fixtures::with_features(&terrain);
            let built = Biome::empty(BiomeTerrain::new(options.clone()))
                .build(seed, region(), &[])
                .expect("Biome builds");
            let alone = reference(options, seed);
            let label = format!("{label} with rivers and roads");
            let covered = assert_same_land(&built, &alone, DVec2::ZERO, &label);
            features += covered.features;
            wet_points += covered.wet_points;
        }
    }

    // The comparison must have covered features and water, not only heights.
    assert!(features > 0, "no recipe planned any rivers or roads");
    assert!(wet_points > 0, "no grid point had water");
}

#[test]
fn inline_terrain_builds_the_same_land_and_takes_the_world_seed() {
    for terrain in support::terrains() {
        // An inline seed is replaced by the World's.
        let inline = Biome::empty(BiomeTerrain::new(TerrainOptions {
            default_seed: 12345,
            ..terrain.terrain.clone()
        }));
        for seed in SEEDS {
            let label = format!("inline {} seed {seed}", terrain.name);
            let resolved = inline.terrain_options(seed);
            assert_eq!(resolved.default_seed, seed);
            let built = inline.build(seed, region(), &[]).expect("Biome builds");
            let alone = reference(terrain.terrain.clone(), seed);
            assert_same_land(&built, &alone, DVec2::ZERO, &label);
        }
    }
}

#[test]
fn invalid_inline_terrain_is_an_error() {
    let mut options = support::terrain("plains").terrain.clone();
    options.base.erosion = f32::NAN;
    let biome = Biome::empty(BiomeTerrain::new(options));
    assert!(matches!(
        biome.build(0, region(), &[]),
        Err(procgena_biome::BiomeError::Options(_))
    ));
}

#[test]
fn unknown_terrain_recipe_is_an_error_when_read() {
    use procgena_core::recipe::RecipeFileError;
    let error = support::library()
        .read::<procgena_biome::BiomeFile>("odd", "biome:\n  terrain: PLAINS\n")
        .expect_err("PLAINS names no Terrain recipe");
    let RecipeFileError::Setting { path, message } = &error else {
        panic!("expected an error at a setting, got {error:?}");
    };
    assert_eq!(path, "biome.terrain");
    assert!(message.contains("PLAINS"), "{message}");
}

#[test]
fn stitched_biomes_build_the_same_world_as_stitched_terrains() {
    // Plains to the west of mountains, as a World of bare land will build them.
    let west = DVec2::new(-SIDE, 0.0);
    let pairs = [
        (RegionId(1), west, support::terrain("plains")),
        (RegionId(2), DVec2::ZERO, support::terrain("mountains")),
    ];
    for seed in SEEDS {
        let from_biomes = pairs.clone().map(|(id, origin, terrain)| RegionSpec {
            id,
            polygon: square(origin),
            options: BiomeRecipe::find(&support::library(), &terrain.key)
                .expect("every recipe has an empty Biome")
                .biome
                .terrain_options(seed),
        });
        let from_terrains = pairs.clone().map(|(id, origin, terrain)| RegionSpec {
            id,
            polygon: square(origin),
            options: TerrainOptions {
                default_seed: seed,
                ..terrain.terrain.clone()
            },
        });
        let convergence = Convergence::default();
        let elevation = Elevation::flat();
        let a = StitchedWorld::build(from_biomes.to_vec(), &convergence, &elevation)
            .expect("world builds");
        let b = StitchedWorld::build(from_terrains.to_vec(), &convergence, &elevation)
            .expect("world builds");

        assert_eq!(a.agreements(), b.agreements(), "seed {seed}: agreements");
        for (ta, tb) in a.terrains().iter().zip(b.terrains()) {
            let origin = pairs
                .iter()
                .find(|(id, ..)| *id == ta.region().id)
                .expect("region exists")
                .1;
            let label = format!("stitched region {} seed {seed}", ta.region().id.0);
            assert_same_land(ta, tb, origin, &label);
        }
    }
}

#[test]
fn built_in_keys_are_unique_and_find_finds_them() {
    let library = support::library();
    let recipes = BiomeRecipe::built_in(&library).unwrap();
    assert_eq!(
        recipes.iter().filter(|p| p.biome.is_empty()).count(),
        support::terrains().len()
    );
    assert!(recipes.iter().any(|p| p.biome.ecotope_rules.len() >= 2));
    for (i, recipe) in recipes.iter().enumerate() {
        assert!(
            recipes[..i].iter().all(|other| other.key != recipe.key),
            "duplicate key {}",
            recipe.key
        );
        assert_eq!(&BiomeRecipe::find(&library, &recipe.key).unwrap(), recipe);
        assert!(!recipe.name.is_empty() && !recipe.description.is_empty());
    }
    assert!(BiomeRecipe::find(&library, "PLAINS").is_err());
}
