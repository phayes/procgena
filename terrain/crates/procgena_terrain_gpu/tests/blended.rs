//! GPU tests for ground heights within regions, across borders and at
//! junctions where several regions meet.

mod builtin;

use futures_lite::future::block_on;
use glam::DVec2;
use procgena_terrain::cover_map::CoverMap;
use procgena_terrain::lookup::{self, BlendSource, Candidate, CoverPatches, CoverSource, Warp};
use procgena_terrain::{
    BorderWarp, ChunkKey, ElevationOptions, MIN_BLEND, RegionGraph, RegionGraphOptions, RegionKey,
    TerrainOptions,
};
use procgena_terrain_gpu::{
    AreaSample, Captured, Chunk, ClaimRecords, CoverLookups, Generator, Grid, Ground, PointBlocks,
    Source, SurveyDetail, SurveyMemory,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use wgpu::{Buffer, BufferUsages as U, Device, Queue};

const SEED: u32 = 2718;

/// One gentle warp and two strong warps that create isolated patches
/// inside neighbouring regions.
const WARPS: [BorderWarp; 3] = [
    BorderWarp {
        amplitude: 50.0,
        wavelength: 400.0,
        octaves: 2,
    },
    BorderWarp {
        amplitude: 1600.0,
        wavelength: 2400.0,
        octaves: 4,
    },
    BorderWarp {
        amplitude: 2400.0,
        wavelength: 2400.0,
        octaves: 4,
    },
];

/// Device, command queue and terrain generator for a GPU test.
type Gpu = (Device, Queue, Generator);
/// Looks up terrain settings by region key or returns an error message.
type Terrain = fn(RegionKey) -> Result<TerrainOptions, String>;

fn setup() -> Gpu {
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let g = Generator::new(&d).unwrap();
    (d, q, g)
}

/// Reads each sample in `b` as a pair of ground height and underlying World
/// elevation, both in metres.
fn read(d: &Device, q: &Queue, b: &Buffer) -> Vec<[f32; 2]> {
    let staging = d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: b.size(),
        usage: U::COPY_DST | U::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = d.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(b, 0, &staging, 0, b.size());
    q.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    bytemuck::cast_slice(&staging.get_mapped_range(..).unwrap()).to_vec()
}

/// Lists regions that may affect the disc around `centre`. Pass the radius
/// and positive blend widths in metres. Widths are capped at half the site
/// spacing. Panics if the search fails.
fn listed(
    graph: &RegionGraph,
    centre: DVec2,
    radius: f64,
    width: impl Fn(RegionKey) -> f64,
) -> Vec<Candidate> {
    lookup::candidates(graph, centre, radius, f64::INFINITY, |key| {
        Ok::<_, std::convert::Infallible>(width(key))
    })
    .unwrap()
}

/// A test World with a function that assigns terrain settings to region keys.
struct World<F> {
    graph: RegionGraph,
    elevation: ElevationOptions,
    terrain: F,
}

impl<F: Fn(RegionKey) -> Result<TerrainOptions, String>> World<F> {
    /// Creates a World with 2 km site spacing and a maximum lookup
    /// displacement of `amplitude` metres.
    fn new(amplitude: f64, elevation: ElevationOptions, terrain: F) -> Self {
        let warp = BorderWarp {
            amplitude,
            wavelength: 400.0,
            ..BorderWarp::default()
        };
        Self::warped(warp, elevation, terrain)
    }

    /// Applies the requested border warp to a World with sites spaced 2 km apart.
    fn warped(warp: BorderWarp, elevation: ElevationOptions, terrain: F) -> Self {
        let options = RegionGraphOptions {
            warp,
            ..RegionGraphOptions::default()
        };
        Self {
            graph: RegionGraph::new(options, SEED).unwrap(),
            elevation,
            terrain,
        }
    }

    /// Returns the border warp for this test World. Panics if the settings
    /// are invalid.
    fn warp(&self) -> Warp {
        Warp::new(SEED, &self.graph.options().warp).unwrap()
    }

    /// Returns the region's blend width in metres before any cap. Panics if
    /// the terrain lookup fails.
    fn width(&self, key: RegionKey) -> f64 {
        f64::from((self.terrain)(key).unwrap().edges.blend)
    }

    /// Returns each candidate and its share at world point `p` in metres,
    /// including zero shares. Applies the border warp before lookup. Panics
    /// if lookup fails or a share is non-finite.
    fn shares(&self, p: DVec2) -> Vec<(Candidate, f64)> {
        let at = p + self.warp().displacement(p);
        let listed = listed(&self.graph, at, 0.0, |key| self.width(key));
        let weights = lookup::weights(&listed, at);
        assert!(weights.iter().all(|w| w.is_finite()));
        listed.into_iter().zip(weights).collect()
    }

    /// Returns the midpoint between the site of region (0, 0) and its closest
    /// neighbour. This point lies on the unwarped border.
    fn border_point(&self) -> DVec2 {
        let home = self.graph.site(RegionKey(glam::IVec2::ZERO));
        let near = listed(&self.graph, home, 3000.0, |_| 1000.0)
            .into_iter()
            .map(|c| c.site)
            .filter(|&site| site != home)
            .min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)))
            .unwrap();
        0.5 * (home + near)
    }

    /// Returns the first point whose shares satisfy `wanted`. Checks a 150 ×
    /// 150 grid at 20 m intervals around
    /// [`border_point`](Self::border_point). Panics if no sample matches.
    fn point_where(&self, wanted: impl Fn(&[(Candidate, f64)]) -> bool) -> DVec2 {
        let centre = self.border_point();
        for i in 0..150 {
            for j in 0..150 {
                let p = centre + (DVec2::new(f64::from(i), f64::from(j)) - 75.0) * 20.0;
                if wanted(&self.shares(p)) {
                    return p;
                }
            }
        }
        panic!("no such point within 1.5 km of {centre}");
    }

    /// Returns a point where at least three regions each supply more than 20%
    /// of the ground blend. Panics if no such sample is found.
    fn junction_point(&self) -> DVec2 {
        self.point_where(|shares| shares.iter().filter(|(_, w)| *w > 0.2).count() >= 3)
    }
}

impl<F: Fn(RegionKey) -> Result<TerrainOptions, String>> BlendSource for World<F> {
    fn graph(&self) -> &RegionGraph {
        &self.graph
    }

    fn seed(&self) -> u32 {
        SEED
    }

    fn elevation(&self) -> &ElevationOptions {
        &self.elevation
    }

    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String> {
        (self.terrain)(key)
    }
}

/// Sets the underlying World elevation to zero everywhere.
fn level_elevation() -> ElevationOptions {
    let mut e = ElevationOptions::default();
    e.continents.height = 0.0;
    e.uplift.height = 0.0;
    e
}

/// Assigns one of three terrain kinds to each lattice position so that
/// adjacent lattice sites have different kinds.
fn kind(key: RegionKey) -> usize {
    // Odd rows sit half a cell along x, so count columns along the
    // lattice's slanted axis.
    let slanted = key.0.x - key.0.y.div_euclid(2);
    (slanted - key.0.y).rem_euclid(3) as usize
}

/// Returns flat ground for `key`. Index both arrays by terrain [`kind`] and
/// give heights relative to the World elevation and blend widths in metres.
fn level(key: RegionKey, heights: [f32; 3], widths: [f32; 3]) -> TerrainOptions {
    let mut t = TerrainOptions::default();
    t.base.swells.height = 0.0;
    t.base.hills.height = 0.0;
    t.base.elevation = heights[kind(key)];
    t.edges.blend = widths[kind(key)];
    t
}

/// Assigns a different flat height and blend width to each terrain kind.
fn terrace(key: RegionKey) -> Result<TerrainOptions, String> {
    Ok(level(key, [0.0, 300.0, 120.0], [100.0, 150.0, 400.0]))
}

/// Returns flat ground at the World elevation for kinds 0 and 1 and 300 m
/// higher for kind 2. Each kind has a different blend width.
fn plateau(key: RegionKey) -> Result<TerrainOptions, String> {
    Ok(level(key, [0.0, 0.0, 300.0], [100.0, 150.0, 250.0]))
}

/// Returns flat ground 300 m above the World elevation. The kinds differ in
/// blend width and in hill settings that have no effect at zero hill height.
fn one_ground_written_three_ways(key: RegionKey) -> Result<TerrainOptions, String> {
    let mut t = level(key, [300.0; 3], [100.0, 150.0, 400.0]);
    t.base.hills.wavelength = [90.0, 150.0, 260.0][kind(key)];
    t.base.hills.roughness = [0.3, 0.5, 0.6][kind(key)];
    Ok(t)
}

/// Returns the same rolling ground for all three kinds. Only the blend width,
/// the number of zero-weight noise layers and the sign of zero erosion vary.
fn one_rolling_ground_written_three_ways(key: RegionKey) -> Result<TerrainOptions, String> {
    let mut t = TerrainOptions::default();
    t.base.swells.roughness = 0.0;
    t.base.swells.octaves = [1, 3, 6][kind(key)];
    t.base.erosion = [0.0, -0.0, 0.0][kind(key)];
    t.edges.blend = [100.0, 150.0, 400.0][kind(key)];
    Ok(t)
}

/// Varies elevation, swells, hills, erosion and blend width by region kind.
fn rolling(key: RegionKey) -> Result<TerrainOptions, String> {
    let k = kind(key);
    let mut t = TerrainOptions::default();
    t.base.elevation = [5.0, 60.0, 25.0][k];
    t.base.swells.height = [4.0, 25.0, 10.0][k];
    t.base.swells.wavelength = [900.0, 1500.0, 700.0][k];
    t.base.hills.height = [1.0, 12.0, 5.0][k];
    t.base.hills.wavelength = [120.0, 260.0, 90.0][k];
    t.base.hills.octaves = 3;
    t.base.erosion = [0.0, 1.5, 0.5][k];
    t.edges.blend = [120.0, 200.0, 350.0][k];
    Ok(t)
}

/// Returns GPU ground heights in metres, row by row with x varying fastest.
/// Pass the first world point and sample spacing in metres and the grid
/// dimensions in samples. Panics if sampling fails, the count is wrong or any
/// height is non-finite.
fn area(
    (d, q, g): &Gpu,
    world: &dyn BlendSource,
    first: DVec2,
    step: f64,
    width: u32,
    depth: u32,
) -> Vec<f32> {
    let mut enc = d.create_command_encoder(&Default::default());
    let heights = g
        .sample_blended_area(&mut enc, world, first, step, width, depth)
        .unwrap();
    q.submit([enc.finish()]);
    let heights: Vec<f32> = read(d, q, &heights).into_iter().map(|h| h[0]).collect();
    assert_eq!(heights.len(), (width * depth) as usize);
    assert!(heights.iter().all(|h| h.is_finite()));
    heights
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_world_of_one_terrain_matches_that_terrain_alone() {
    let gpu = setup();
    let (d, q, g) = &gpu;
    let mountains = builtin::options("mountains");
    let world = World::new(50.0, ElevationOptions::default(), {
        let mountains = mountains.clone();
        move |_| Ok(mountains.clone())
    });

    // Sample four 512 m chunks around the unwarped border.
    let border = world.border_point();
    let chunk = ChunkKey::size_at(3);
    let first = ChunkKey::new(
        (border.x / chunk).floor() as i64 - 1,
        (border.y / chunk).floor() as i64 - 1,
        3,
    );
    let grid = Grid {
        first,
        width: 2,
        depth: 2,
    };
    let mut enc = d.create_command_encoder(&Default::default());
    let blended = g.sample_blended(&mut enc, grid, &world).unwrap();
    let alone = g
        .sample(&mut enc, grid, &Source::new(mountains, SEED))
        .unwrap();
    q.submit([enc.finish()]);

    // Allow 0.1 mm for differences in how the two shaders round ground
    // heights. The underlying elevation must match exactly.
    let (blended, alone) = (read(d, q, blended.heights()), read(d, q, alone.heights()));
    assert_eq!(blended.len(), alone.len());
    for (a, b) in blended.iter().zip(&alone) {
        assert!(a[0].is_finite());
        assert_eq!(a[1].to_bits(), b[1].to_bits(), "world elevation");
        assert!(
            (a[0] - b[0]).abs() <= 1.0e-4,
            "{} blended, {} alone",
            a[0],
            b[0]
        );
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn inside_a_region_the_ground_is_its_terrain_exactly() {
    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let mixed = World::new(50.0, ElevationOptions::default(), {
        let recipes = recipes.clone();
        move |key| Ok(recipes[kind(key)].clone())
    });

    // Use each recipe alone as a reference for the same area of the mixed
    // World.
    let (step, side) = (4.0, 256);
    let first = mixed.border_point() - DVec2::splat(0.5 * step * f64::from(side));
    let blended = area(&gpu, &mixed, first, step, side, side);
    let alone = recipes.map(|recipe| {
        let world = World::new(50.0, ElevationOptions::default(), move |_| {
            Ok(recipe.clone())
        });
        area(&gpu, &world, first, step, side, side)
    });

    // Compare heights bit for bit when only one region is listed for the
    // entire 5 m radius around the warped lookup point.
    let warp = mixed.warp();
    let width = |key| mixed.width(key);
    let (mut inside, mut beside_another) = ([0; 3], 0);
    for (i, &found) in blended.iter().enumerate() {
        let (x, z) = (i as u32 % side, i as u32 / side);
        let p = first + DVec2::new(x.into(), z.into()) * step;
        let at = p + warp.displacement(p);
        let near = listed(&mixed.graph, at, 5.0, width);
        let [owner] = near.as_slice() else {
            continue;
        };
        let k = kind(owner.key);
        inside[k] += 1;
        assert_eq!(
            found.to_bits(),
            alone[k][i].to_bits(),
            "{found} blended and {} alone at {p}",
            alone[k][i]
        );

        // Count interior samples whose block lists several terrain kinds. Add
        // seven to each sample index to match the shader's block layout.
        let (column, row) = (x + 7, z + 7);
        let block = DVec2::new(f64::from(column / 8), f64::from(row / 8));
        let centre = first + step + (block - 1.0) * (8.0 * step) + 4.0 * step;
        let reach = 4.0 * std::f64::consts::SQRT_2 * step;
        let near = lookup::candidates_on_ground(
            &mixed.graph,
            &warp,
            centre,
            reach,
            f64::INFINITY,
            |key| Ok::<_, std::convert::Infallible>(width(key)),
        );
        let kinds: std::collections::BTreeSet<usize> =
            near.unwrap().iter().map(|c| kind(c.key)).collect();
        beside_another += usize::from(kinds.len() > 1);
    }
    // Require samples well inside two terrain kinds, near potential blends
    // and inside one region of a block with several kinds.
    assert!(
        inside.iter().filter(|&&n| n > 2000).count() >= 2,
        "{inside:?} samples inside each terrain"
    );
    assert!(inside.iter().sum::<usize>() < blended.len() - 2000);
    assert!(beside_another > 500, "{beside_another} samples");
}

/// Compares GPU heights near a junction against flat terrain blended with
/// CPU weights. Returns the maximum absolute error in metres and two sample
/// counts, one for at least two contributors and one for at least three.
fn against_the_lookup(terrain: Terrain, warp: BorderWarp) -> (f64, usize, usize) {
    let gpu = setup();
    let world = World::warped(warp, level_elevation(), terrain);
    let (step, side) = (4.0, 256);
    let first = world.junction_point() - DVec2::splat(0.5 * step * f64::from(side));
    let heights = area(&gpu, &world, first, step, side, side);

    let (mut worst, mut two, mut three): (f64, _, _) = (0.0, 0, 0);
    for (i, &found) in heights.iter().enumerate() {
        let (x, z) = (i as u32 % side, i as u32 / side);
        let shares = world.shares(first + DVec2::new(x.into(), z.into()) * step);
        let expected: f64 = shares
            .iter()
            .map(|(c, w)| w * f64::from(terrain(c.key).unwrap().base.elevation))
            .sum();
        let sharing = shares.iter().filter(|(_, w)| *w > 0.0).count();
        two += usize::from(sharing > 1);
        three += usize::from(sharing > 2);
        worst = worst.max((f64::from(found) - expected).abs());
    }
    (worst, two, three)
}

#[test]
#[ignore = "requires a compute adapter"]
fn level_ground_blends_as_the_lookup_says() {
    // Check straight and warped borders both when all heights differ and when
    // two terrain kinds share a height.
    let straight = BorderWarp {
        amplitude: 0.0,
        ..BorderWarp::default()
    };
    for (terrain, name) in [(terrace as Terrain, "terraces"), (plateau, "a plateau")] {
        for warp in [straight].into_iter().chain(WARPS) {
            let (worst, two, three) = against_the_lookup(terrain, warp);
            let amplitude = warp.amplitude;
            assert!(
                two > 10_000 && three > 1000,
                "{name} at amplitude {amplitude}: {two} samples in a blend, {three} of three"
            );
            assert!(
                worst < 0.01,
                "{name} at amplitude {amplitude}: {worst} m from the lookup's blend"
            );
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn regions_of_the_same_ground_do_not_blend() {
    let gpu = setup();
    // Hill settings should have no effect when hill height is zero.
    let world = World::new(50.0, level_elevation(), one_ground_written_three_ways);
    let first = world.junction_point() - DVec2::splat(256.0);
    let heights = area(&gpu, &world, first, 2.0, 256, 256);
    assert!(heights.iter().all(|h| h.to_bits() == 300f32.to_bits()));

    // Use the first rolling terrain everywhere as a reference. Switching
    // among equivalent settings must preserve every bit of each height.
    let written = one_rolling_ground_written_three_ways;
    let three = World::new(50.0, ElevationOptions::default(), written);
    let one = World::new(50.0, ElevationOptions::default(), move |_| {
        written(RegionKey(glam::IVec2::ZERO))
    });
    let (three, one) = (
        area(&gpu, &three, first, 2.0, 256, 256),
        area(&gpu, &one, first, 2.0, 256, 256),
    );
    let differing = three
        .iter()
        .zip(&one)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count();
    assert_eq!(differing, 0, "of {} samples", three.len());
}

#[test]
#[ignore = "requires a compute adapter"]
fn wandering_borders_move_the_blend() {
    let gpu = setup();
    let straight = World::new(0.0, level_elevation(), terrace);
    let wandering = World::new(50.0, level_elevation(), terrace);
    let first = straight.border_point() - DVec2::splat(256.0);
    let (a, b) = (
        area(&gpu, &straight, first, 4.0, 128, 128),
        area(&gpu, &wandering, first, 4.0, 128, 128),
    );
    let moved = a
        .iter()
        .zip(&b)
        .filter(|(a, b)| (*a - *b).abs() > 1.0)
        .count();
    assert!(moved > 500, "only {moved} samples moved by more than 1 m");
}

/// Returns the largest absolute changes in height and in slope along rows and
/// columns. Sample from `first` with `side / step` points per axis, rounded
/// down. Give positions and distances in metres.
fn largest_steps(
    gpu: &Gpu,
    world: &dyn BlendSource,
    first: DVec2,
    side: f64,
    step: f64,
) -> (f64, f64) {
    let n = (side / step) as usize;
    let h = area(gpu, world, first, step, n as u32, n as u32);
    let (mut height, mut slope): (f64, f64) = (0.0, 0.0);
    for line in 0..n {
        for (start, stride) in [(line * n, 1), (line, n)] {
            let along: Vec<f64> = (0..n).map(|k| f64::from(h[start + k * stride])).collect();
            let slopes: Vec<f64> = along.windows(2).map(|p| (p[1] - p[0]) / step).collect();
            height = along
                .windows(2)
                .map(|p| (p[1] - p[0]).abs())
                .fold(height, f64::max);
            slope = slopes
                .windows(2)
                .map(|s| (s[1] - s[0]).abs())
                .fold(slope, f64::max);
        }
    }
    (height, slope)
}

#[test]
#[ignore = "requires a compute adapter"]
fn blended_ground_has_no_steps_or_creases() {
    let gpu = setup();
    // A step in height or a crease in slope would persist as the spacing
    // shrinks. Check that both differences shrink near the junction.
    let world = World::new(50.0, level_elevation(), rolling);
    let first = world.junction_point() - DVec2::splat(80.0);
    let (coarse_step, coarse_slope) = largest_steps(&gpu, &world, first, 160.0, 0.5);
    let (fine_step, fine_slope) = largest_steps(&gpu, &world, first, 160.0, 0.125);
    assert!(coarse_step > 0.0 && coarse_slope > 0.0);
    assert!(
        fine_step < 0.35 * coarse_step,
        "heights step by {coarse_step} m at 0.5 m and still by {fine_step} m at 0.125 m"
    );
    assert!(
        fine_slope < 0.4 * coarse_slope,
        "slopes change by {coarse_slope} at 0.5 m and still by {fine_slope} at 0.125 m"
    );
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_third_region_leaves_no_crease_on_a_border() {
    let gpu = setup();
    // Look for a crease where the slope towards the plateau crosses the
    // border between two low regions.
    let world = World::new(50.0, level_elevation(), plateau);
    let of = |shares: &[(Candidate, f64)], k: usize| -> f64 {
        shares
            .iter()
            .filter(|(c, _)| kind(c.key) == k)
            .map(|(_, w)| w)
            .sum()
    };

    // Find nearly equal shares of the two low kinds where the plateau
    // contributes between 15% and 30%.
    let near = world.point_where(|shares| {
        let (a, b, high) = (of(shares, 0), of(shares, 1), of(shares, 2));
        a > high && b > high && (a - b).abs() < 0.05 && (0.15..0.3).contains(&high)
    });

    // Choose the strongest contributor of each low kind. Measure how far the
    // warped point lies from the line halfway between their sites.
    let site = |k: usize| {
        let shares = world.shares(near);
        let (region, _) = shares
            .iter()
            .filter(|(c, _)| kind(c.key) == k)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        region.site
    };
    let (a, b) = (site(0), site(1));
    let warp = world.warp();
    let across = (a - b).normalize();
    let warped = |t: f64| {
        let p = near + across * t;
        p + warp.displacement(p)
    };
    let lean = |t: f64| lookup::Bisector::new(a, b, warped(t)).offset;

    // Bisect the interval to find where the warped point crosses the line.
    let (mut low, mut high) = (-60.0, 60.0);
    assert!(lean(low) < 0.0 && lean(high) > 0.0);
    for _ in 0..50 {
        let middle = 0.5 * (low + high);
        if lean(middle) < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let middle = 0.5 * (low + high);
    let on_border = near + across * middle;

    // Check that the two low sites tie for nearest, the plateau still
    // contributes and the sample square spans the border.
    let shares = world.shares(on_border);
    let third = of(&shares, 2);
    assert!((0.1..0.4).contains(&third), "the third region has {third}");
    let at = warped(middle);
    assert!((at.distance(a) - at.distance(b)).abs() < 1e-6);
    assert!(
        shares
            .iter()
            .all(|(c, _)| c.site == a || c.site == b || at.distance(c.site) > at.distance(a))
    );
    assert!(lean(middle + 8.0) > 0.0 && lean(middle - 8.0) < 0.0);
    let first = on_border - DVec2::splat(16.0);
    let (_, coarse) = largest_steps(&gpu, &world, first, 32.0, 0.5);
    let (_, fine) = largest_steps(&gpu, &world, first, 32.0, 0.125);
    // Finer sampling should reduce the largest change in slope.
    assert!(coarse > 0.0 && coarse < 0.05, "{coarse} at 0.5 m");
    assert!(
        fine < 0.4 * coarse,
        "slopes change by {coarse} at 0.5 m and still by {fine} at 0.125 m"
    );
}

#[test]
#[ignore = "requires a compute adapter"]
fn neighbouring_chunks_agree_bit_for_bit() {
    let gpu = setup();
    let (d, q, g) = &gpu;
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let home = recipes[0].clone();
    let world = World::new(50.0, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });

    // Sample two neighbouring chunks separately near a region border.
    let border = world.border_point();
    let west = ChunkKey::new(
        (border.x / 64.0).floor() as i64 - 1,
        (border.y / 64.0).floor() as i64,
        0,
    );
    let east = ChunkKey::new(west.x + 1, west.z, 0);
    let mut enc = d.create_command_encoder(&Default::default());
    let fields = [west, east].map(|key| {
        g.sample_blended(&mut enc, Grid::single(key), &world)
            .unwrap()
    });
    let alone = g
        .sample(&mut enc, Grid::single(west), &Source::new(home, SEED))
        .unwrap();
    q.submit([enc.finish()]);
    let [west, east] = fields.map(|f| read(d, q, f.heights()));

    // Each chunk includes the shared edge and one extra sample on every side.
    // Compare all three overlapping columns.
    let stride = 67;
    assert_eq!(west.len(), stride * stride);
    assert!(west.iter().chain(&east).all(|h| h[0].is_finite()));
    for row in 0..stride {
        for column in 0..3 {
            let (a, b) = (
                west[row * stride + 64 + column],
                east[row * stride + column],
            );
            assert_eq!(
                a.map(f32::to_bits),
                b.map(f32::to_bits),
                "row {row}, column {column}: {a:?} and {b:?}"
            );
        }
    }
    // Check that the western chunk differs from region (0, 0)'s terrain alone.
    let alone = read(d, q, alone.heights());
    assert!(
        west.iter()
            .zip(&alone)
            .any(|(a, b)| (a[0] - b[0]).abs() > 0.5)
    );
}

/// Builds the mesh of chunk `key` from `world` on its own and reads it back.
fn mesh((d, q, g): &Gpu, world: &dyn BlendSource, key: ChunkKey) -> Captured {
    let ground = Ground::World(world);
    let chunk = Chunk::new(d, key);
    let mut enc = d.create_command_encoder(&Default::default());
    let field = g
        .sample_ground(&mut enc, Grid::single(key), ground)
        .unwrap();
    g.build(&mut enc, &field, &chunk, 1).unwrap();
    let capture = g.capture(&mut enc, &field, ground, &chunk, 1, 8.0).unwrap();
    q.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    capture
        .staging()
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    capture.read().unwrap()
}

/// Returns the vertices of chunk `key`'s mesh on the line where world x (or
/// z, for `axis` 1) is `at`: distance along the line in centimetres, then the
/// bits of the height and normal.
fn side(key: ChunkKey, mesh: &Captured, axis: usize, at: f64) -> BTreeMap<i64, [u32; 4]> {
    let origin = key.min_corner();
    let centimetres = |m: f64| (m * 100.0).round() as i64;
    let on_line = mesh.vertices.iter().filter_map(|v| {
        let [x, height, z] = v.position;
        let p = origin + DVec2::new(f64::from(x), f64::from(z));
        let bits = [height, v.normal[0], v.normal[1], v.normal[2]].map(f32::to_bits);
        (centimetres(p[axis]) == centimetres(at)).then(|| (centimetres(p[1 - axis]), bits))
    });
    on_line.collect()
}

#[test]
#[ignore = "requires a compute adapter"]
fn meshes_match_bit_for_bit_at_every_level_whatever_the_build_order() {
    for warp in WARPS {
        eprintln!("borders wander by up to {} m", warp.amplitude);
        assert_meshes_match(warp);
    }
}

/// Checks shared edges near a junction at levels 0 through 6 and verifies
/// that build order leaves the meshes unchanged.
fn assert_meshes_match(warp: BorderWarp) {
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::warped(warp, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });
    let junction = world.junction_point();
    let (first_gpu, second_gpu) = (setup(), setup());
    for level in 0..=6 {
        // Build four chunks that meet near a junction, each on its own.
        let size = ChunkKey::size_at(level);
        let corner = (junction / size).round();
        let keys = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
            .map(|(x, z)| ChunkKey::new(corner.x as i64 + x, corner.y as i64 + z, level));
        let meshes = keys.map(|key| mesh(&first_gpu, &world, key));

        // Build them again from nothing, in the opposite order.
        for (key, before) in keys.iter().zip(&meshes).rev() {
            let again = mesh(&second_gpu, &world, *key);
            assert_eq!(again.indices, before.indices, "{key}");
            assert_eq!(
                bytemuck::cast_slice::<_, u32>(&again.vertices),
                bytemuck::cast_slice::<_, u32>(&before.vertices),
                "{key}"
            );
            assert_eq!(
                bytemuck::cast_slice::<_, u32>(&again.rim),
                bytemuck::cast_slice::<_, u32>(&before.rim),
                "{key}"
            );
        }

        // Neighbours have the same vertices, heights and normals along the
        // side they share.
        for (a, b, axis) in [(0, 1, 0), (2, 3, 0), (0, 2, 1), (1, 3, 1)] {
            let at = corner[axis] * size;
            let ours = side(keys[a], &meshes[a], axis, at);
            let theirs = side(keys[b], &meshes[b], axis, at);
            assert!(ours.len() > 64, "level {level}: {} vertices", ours.len());
            assert_eq!(ours, theirs, "{} and {}", keys[a], keys[b]);
        }

        // Through level 4, a chunk also matches a finer one beside it.
        if (1..=4).contains(&level) {
            let finer = ChunkKey::new(2 * keys[3].x, 2 * keys[3].z, level - 1);
            let at = corner.x * size;
            let ours = side(keys[2], &meshes[2], 0, at);
            let theirs = side(finer, &mesh(&first_gpu, &world, finer), 0, at);
            assert!(theirs.len() > 64);
            for (along, bits) in theirs {
                assert_eq!(ours.get(&along), Some(&bits), "{} and {finer}", keys[2]);
            }
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_point_is_the_same_whichever_request_samples_it() {
    let gpu = setup();
    for warp in WARPS {
        assert_points_match(&gpu, warp);
    }
}

/// Checks for bitwise agreement between individual heights near a junction
/// and the same samples in a long strip.
fn assert_points_match(gpu: &Gpu, warp: BorderWarp) {
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::warped(warp, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });

    // Compare a square around the junction with the same square at the end of
    // each strip. Extending by whole blocks preserves alignment while
    // changing which regions the request visits first.
    let junction = world.junction_point().floor();
    let first = junction - DVec2::splat(64.0);
    let alone = area(gpu, &world, first, 1.0, 128, 128);
    for (shift, name) in [
        (DVec2::new(4096.0, 0.0), "west"),
        (DVec2::new(0.0, 4096.0), "north"),
    ] {
        let (columns, rows) = (128 + shift.x as u32, 128 + shift.y as u32);
        let strip = area(gpu, &world, first - shift, 1.0, columns, rows);
        let mut differing = 0;
        for row in 0..128 {
            for column in 0..128 {
                let far = (row + shift.y as usize) * columns as usize + column + shift.x as usize;
                differing +=
                    usize::from(alone[row * 128 + column].to_bits() != strip[far].to_bits());
            }
        }
        assert_eq!(differing, 0, "of {} samples, from the {name}", 128 * 128);
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn heights_read_back_in_tiles_match_one_request() {
    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::new(50.0, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });

    // Exercise full and partial tiles along both axes.
    let (width, depth) = (600, 530);
    let first = world.junction_point() - DVec2::splat(512.0);
    let whole = area(&gpu, &world, first, 2.0, width, depth);
    let (_, queue, generator) = &gpu;
    let read =
        |width, depth| generator.read_blended_heights(queue, &world, first, 2.0, width, depth);
    let tiled = read(width, depth).unwrap();
    assert_eq!(tiled.len(), whole.len());
    let differing = tiled
        .iter()
        .zip(&whole)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count();
    assert_eq!(differing, 0, "of {} samples", whole.len());

    // Reject zero width and zero depth independently.
    assert!(read(0, 8).is_err());
    assert!(read(8, 0).is_err());
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_world_terrain_blends_as_its_parts_do() {
    use procgena_terrain::{Elevation, RegionId, WorldTerrain, WorldTerrainOptions};

    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);

    // Compare `WorldTerrain` with a test World that supplies the same graph,
    // seed, elevation and terrain settings separately.
    let parts = World::new(50.0, ElevationOptions::default(), {
        let recipes = recipes.clone();
        move |key| Ok(recipes[kind(key)].clone())
    });
    let options = WorldTerrainOptions {
        seed: SEED,
        regions: *parts.graph.options(),
        ..WorldTerrainOptions::default()
    };
    let source = move |region: RegionId, _: DVec2, _: &Elevation| {
        recipes[kind(RegionKey::from_id(region))].clone()
    };
    let whole = WorldTerrain::new(options, std::sync::Arc::new(source)).unwrap();

    let first = parts.junction_point() - DVec2::splat(256.0);
    let (whole, parts) = (
        area(&gpu, &whole, first, 2.0, 256, 256),
        area(&gpu, &parts, first, 2.0, 256, 256),
    );
    let differing = whole
        .iter()
        .zip(&parts)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count();
    assert_eq!(differing, 0, "of {} samples", whole.len());
}

#[test]
#[ignore = "requires a compute adapter"]
fn requests_the_blend_cannot_serve_are_errors() {
    let (d, _queue, g) = setup();
    let mut enc = d.create_command_encoder(&Default::default());
    let grid = Grid::single(ChunkKey::new(0, 0, 0));

    // Distinguish a missing terrain from one with an invalid blend width.
    let unknown = World::new(50.0, ElevationOptions::default(), |key| {
        Err(format!("no terrain for {key:?}"))
    });
    let error = g.sample_blended(&mut enc, grid, &unknown).err().unwrap();
    assert!(error.contains("no terrain for"), "{error}");
    let invalid = World::new(50.0, ElevationOptions::default(), |_| {
        let mut t = TerrainOptions::default();
        t.edges.blend = 0.5;
        Ok(t)
    });
    let error = g.sample_blended(&mut enc, grid, &invalid).err().unwrap();
    assert!(error.contains("edges.blend"), "{error}");

    // Check zero spacing and zero columns separately.
    let world = World::new(50.0, ElevationOptions::default(), terrace);
    for (step, width) in [(0.0, 8), (1.0, 0)] {
        let area = g.sample_blended_area(&mut enc, &world, DVec2::ZERO, step, width, 8);
        assert!(area.is_err());
    }

    // The spacing limit should allow levels 0 through 9 at all three locations.
    for (x, z) in [(0, 0), (-3, 7), (1000, -2000)] {
        for level in 0..=11 {
            let chunk = Grid::single(ChunkKey::new(x, z, level));
            match g.sample_blended(&mut enc, chunk, &world) {
                Ok(_) => assert!(level <= 9, "level {level} at ({x}, {z})"),
                Err(error) => {
                    assert!(level > 9, "level {level} at ({x}, {z}): {error}");
                    assert!(error.contains("too far apart"), "{error}");
                }
            }
        }
    }

    // Even a one-point request must supply a supported spacing.
    let error = g
        .sample_blended_area(&mut enc, &world, DVec2::ZERO, 20_000.0, 1, 1)
        .err()
        .unwrap();
    assert!(error.contains("too far apart"), "{error}");

    // This chunk lies beyond the range of region keys.
    let far = Grid::single(ChunkKey::new(1 << 40, 0, 0));
    let error = g.sample_blended(&mut enc, far, &world).err().unwrap();
    assert!(error.contains("beyond the regions"), "{error}");
}

/// Test World with region-specific cover mixing.
struct Covered<F> {
    world: World<F>,
    /// Cover reach and patch size in metres.
    cover: CoverPatches,
    map: CoverMap,
    /// Count of region cover requests.
    asked: AtomicUsize,
}

impl<F: Fn(RegionKey) -> Result<TerrainOptions, String>> BlendSource for Covered<F> {
    fn graph(&self) -> &RegionGraph {
        &self.world.graph
    }

    fn seed(&self) -> u32 {
        SEED
    }

    fn elevation(&self) -> &ElevationOptions {
        &self.world.elevation
    }

    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String> {
        (self.world.terrain)(key)
    }
}

impl<F: Fn(RegionKey) -> Result<TerrainOptions, String>> CoverSource for Covered<F> {
    fn cover(&self, key: RegionKey) -> Result<CoverPatches, String> {
        self.asked.fetch_add(1, Ordering::Relaxed);

        // Give alternate regions smaller patches and one third of the reach.
        let mut cover = self.cover;
        if (key.0.x + key.0.y).rem_euclid(2) == 1 {
            cover.width = (cover.width / 3.0).max(f64::from(MIN_BLEND));
            cover.wavelength /= 2.0;
        }
        Ok(cover)
    }

    fn max_cover(&self) -> f64 {
        self.cover.width
    }

    fn cover_map(&self) -> &CoverMap {
        &self.map
    }
}

impl<F: Fn(RegionKey) -> Result<TerrainOptions, String>> Covered<F> {
    /// Adds cover to `world` with maximum reach `width` and maximum patch
    /// size `wavelength`, both in metres.
    fn new(world: World<F>, width: f64, wavelength: f64) -> Self {
        let map = CoverMap::new(&world.graph, SEED);
        let cover = CoverPatches { width, wavelength };
        Self {
            world,
            cover,
            map,
            asked: AtomicUsize::new(0),
        }
    }

    /// Finds a meeting point for `count` cover regions (up to three).
    /// Panics if there is no match near the world origin.
    fn meeting_point(&self, count: usize) -> DVec2 {
        let (low, side) = (glam::IVec2::splat(-150), 300);
        let window = self.map.window(low, low + side - 1).unwrap();
        let side = side as usize;
        let i = (0..window.len())
            .filter(|i| i % side < side - 1 && i / side < side - 1)
            .find(|&i| {
                let corners = [window[i], window[i + 1], window[i + side]];
                std::collections::HashSet::from(corners).len() == count
            })
            .unwrap();
        let [across, down] = self.map.steps();
        let texel = low + glam::IVec2::new((i % side) as i32, (i / side) as i32);
        across * f64::from(texel.x) + down * f64::from(texel.y)
    }
}

/// Builds a flat World with a maximum cover reach of `width` metres.
fn flat_cover(width: f64) -> Covered<impl Fn(RegionKey) -> Result<TerrainOptions, String>> {
    Covered::new(World::new(50.0, level_elevation(), terrace), width, 40.0)
}

/// Surveys a grid of `side` × `side` positions from `first`, `step` metres
/// apart, along x first.
fn survey(
    gpu: &Gpu,
    world: &dyn CoverSource,
    first: DVec2,
    step: f64,
    side: u32,
) -> Vec<AreaSample> {
    survey_area(gpu, world, first, step, [side, side])
}

/// Surveys a rectangular grid of `width` by `depth` positions starting at
/// `first`, with `step` metres between neighbours along each axis.
fn survey_area(
    (d, q, g): &Gpu,
    world: &dyn CoverSource,
    first: DVec2,
    step: f64,
    [width, depth]: [u32; 2],
) -> Vec<AreaSample> {
    let mut enc = d.create_command_encoder(&Default::default());
    let area = g
        .sample_cover_area(&mut enc, world, first, step, width, depth)
        .unwrap();
    q.submit([enc.finish()]);
    bytemuck::cast_slice(&read(d, q, area.samples())).to_vec()
}

/// Returns a full survey of `points`, including landforms and cover regions.
fn survey_points(
    gpu: &Gpu,
    world: &dyn CoverSource,
    blocks: PointBlocks,
    points: &[[f32; 4]],
    lookups: &CoverLookups,
) -> Vec<AreaSample> {
    survey_points_for(SurveyDetail::Landforms, gpu, world, blocks, points, lookups)
}

/// Surveys `points` in `sample_cover_points` format at the requested detail
/// level. Oversized, prefilled buffers let the test check for writes past the
/// requested samples.
fn survey_points_for(
    detail: SurveyDetail,
    (d, q, g): &Gpu,
    world: &dyn CoverSource,
    blocks: PointBlocks,
    points: &[[f32; 4]],
    lookups: &CoverLookups,
) -> Vec<AreaSample> {
    let buffer = |contents: &[u8]| {
        let label = None;
        let usage = U::STORAGE | U::COPY_SRC;
        let init = wgpu::util::BufferInitDescriptor {
            label,
            contents,
            usage,
        };
        wgpu::util::DeviceExt::create_buffer_init(d, &init)
    };
    let used = |bytes: usize| buffer(&vec![0x3f; (points.len() + 100) * bytes]);
    let samples = used(size_of::<AreaSample>());
    let memory = SurveyMemory {
        samples: &samples,
        heights: &used(detail.heights() as usize * 8),
        lookups,
        detail,
        owners: true,
    };

    let positions = buffer(bytemuck::cast_slice(points));
    let count = points.len() as u32;
    let mut enc = d.create_command_encoder(&Default::default());
    g.sample_cover_points(&mut enc, world, blocks, &positions, count, memory)
        .unwrap();
    q.submit([enc.finish()]);
    let read: Vec<AreaSample> = bytemuck::cast_slice(&read(d, q, &samples)).to_vec();

    // Check that unused buffer space stays untouched.
    let (surveyed, rest) = read.split_at(points.len());
    assert!(
        bytemuck::cast_slice::<_, u8>(rest)
            .iter()
            .all(|&b| b == 0x3f)
    );
    surveyed.to_vec()
}

#[test]
#[ignore = "requires a compute adapter"]
fn cover_comes_in_patches_and_only_from_the_region_away_from_borders() {
    let gpu = setup();
    let world = flat_cover(300.0);

    // Only the local region can supply cover beyond its neighbours' reach.
    let (first, key) = (0..900)
        .map(|i| DVec2::new(f64::from(i % 30), f64::from(i / 30)) * 100.0)
        .find_map(|first| {
            let near = world.map.cover_near(&world, first, first + 128.0).unwrap();
            (near.len() == 1).then(|| (first, near[0].0))
        })
        .unwrap();
    let inside = survey(&gpu, &world, first, 4.0, 32);
    assert!(inside.iter().all(|s| s.region_key() == key));

    // Along a border both regions appear, and samples a metre apart mostly
    // agree because the patches are far wider than that.
    let (side, border) = (256, world.meeting_point(2).floor());
    let mixed = survey(&gpu, &world, border - 128.0, 1.0, side);
    let regions: std::collections::HashSet<_> = mixed.iter().map(|s| s.region).collect();
    assert!(regions.len() >= 2, "{regions:?}");
    let changes = mixed
        .chunks(side as usize)
        .flat_map(|row| row.windows(2))
        .filter(|pair| pair[0].region != pair[1].region)
        .count();
    let most = mixed.len() / 10;
    assert!(changes > 100 && changes < most, "{changes} of {most}");
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_cover_survey_is_the_same_whichever_request_makes_it() {
    let gpu = setup();
    for warp in WARPS {
        assert_surveys_match(&gpu, warp);
    }
}

/// Compares ground and cover at three-way junctions across small, large
/// and point-by-point surveys.
fn assert_surveys_match(gpu: &Gpu, warp: BorderWarp) {
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::warped(warp, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });
    let world = Covered::new(world, 300.0, 30.0);

    // Test ground and cover junctions separately because their locations differ.
    let covers = assert_surveys_match_around(gpu, &world, world.meeting_point(3));
    assert!(covers.len() >= 2, "{covers:?}");
    assert_surveys_match_around(gpu, &world, world.world.junction_point());
}

/// Compares surveys around `middle` and returns the regions supplying cover.
fn assert_surveys_match_around(
    gpu: &Gpu,
    world: &dyn CoverSource,
    middle: DVec2,
) -> std::collections::HashSet<[i32; 2]> {
    // The same square in the corner of a wider area.
    let first = middle.floor() - DVec2::splat(64.0);
    let alone = survey(gpu, world, first, 1.0, 128);
    let wide = survey(gpu, world, first - 256.0, 1.0, 384);
    for row in 0..128 {
        for column in 0..128 {
            let (a, b) = (
                alone[row * 128 + column],
                wide[(row + 256) * 384 + column + 256],
            );
            assert_eq!(bytemuck::bytes_of(&a), bytemuck::bytes_of(&b));
        }
    }

    // The same points, relative to two origins and with different reaches.
    let origin = (first / 32.0).floor() * 32.0;
    // With `gaps`, every third point is marked as unused.
    let points = |lookups: &CoverLookups, origin: DVec2, reach: f64, gaps: bool| {
        let list: Vec<[f32; 4]> = (0..1000)
            .map(|i| {
                let spot = DVec2::new(f64::from(i * 37 % 1009), f64::from(i * 71 % 1013)) / 8.0;
                let p = first + spot - origin;
                let used = if gaps && i % 3 == 0 { 0.0 } else { 1.0 };
                [p.x as f32, p.y as f32, 1.0, used]
            })
            .collect();
        let blocks = PointBlocks {
            origin,
            reach,
            width: 32.0,
        };
        survey_points(gpu, world, blocks, &list, lookups)
    };
    let shared = CoverLookups::default();
    let near = points(&shared, origin, 200.0, false);
    let far = points(&shared, origin - 256.0, 500.0, false);
    let sparse = points(&shared, origin, 200.0, true);
    let bytes = |samples: &[AreaSample]| bytemuck::cast_slice::<_, u8>(samples).to_vec();
    assert!(bytes(&near) == bytes(&far));

    // Compare a reused cache against an empty one.
    let again = points(&shared, origin, 200.0, false);
    let fresh = points(&CoverLookups::default(), origin, 200.0, false);
    assert!(bytes(&again) == bytes(&near) && bytes(&fresh) == bytes(&near));

    // Unused points leave the others as they were.
    for (i, (a, b)) in near.iter().zip(&sparse).enumerate() {
        assert!(i % 3 == 0 || bytes(&[*a]) == bytes(&[*b]), "point {i}");
    }
    alone.iter().map(|s| s.region).collect()
}

#[test]
#[ignore = "requires a compute adapter"]
fn surveys_in_the_same_blocks_look_up_their_regions_once() {
    let gpu = setup();
    let world = flat_cover(240.0);
    let origin = (world.meeting_point(3) / 32.0).floor() * 32.0;
    let blocks = PointBlocks {
        origin,
        reach: 100.0,
        width: 32.0,
    };
    let points = |count: i32, turn: i32| -> Vec<[f32; 4]> {
        (0..count)
            .map(|i| [i * turn % 199, i * 71 % 197].map(|n| n as f32 - 98.0))
            .map(|[x, z]| [x, z, 1.0, 1.0])
            .collect()
    };
    let asked = || world.asked.load(Ordering::Relaxed);

    // Vary the point count while keeping the same blocks.
    let shared = CoverLookups::default();
    survey_points(&gpu, &world, blocks, &points(500, 37), &shared);
    let once = asked();
    assert!(once > 0);
    let others = [(1000, 41), (90, 43)].map(|(count, turn)| points(count, turn));
    let reused = others
        .each_ref()
        .map(|points| survey_points(&gpu, &world, blocks, points, &shared));
    assert_eq!(asked(), once);

    // Check both orders. Only the first survey should look up regions.
    let details = [SurveyDetail::Landforms, SurveyDetail::Slopes];
    for order in [details, [SurveyDetail::Slopes, SurveyDetail::Landforms]] {
        let shared = CoverLookups::default();
        let before = asked();
        let [first, second] = order.map(|detail| {
            survey_points_for(detail, &gpu, &world, blocks, &points(500, 37), &shared);
            asked()
        });
        assert!(first > before && second == first, "{order:?}");
    }
    let once = asked();

    for (points, reused) in others.iter().zip(&reused) {
        let fresh = survey_points(&gpu, &world, blocks, points, &CoverLookups::default());
        let bytes = bytemuck::cast_slice::<AreaSample, u8>;
        assert!(bytes(&fresh) == bytes(reused));
    }
    assert!(asked() > once);

    // Changing blocks should trigger a fresh lookup.
    let once = asked();
    let next = PointBlocks {
        origin: origin + 32.0,
        ..blocks
    };
    survey_points(&gpu, &world, next, &points(90, 37), &shared);
    assert!(asked() > once);
}

#[test]
#[ignore = "requires a compute adapter"]
fn leaving_out_landforms_changes_nothing_else() {
    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::new(50.0, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });
    let world = Covered::new(world, 300.0, 30.0);
    let mut forms = std::collections::HashSet::new();
    for middle in [world.world.junction_point(), world.meeting_point(3)] {
        for width in [1.0, 32.0] {
            // Set the last float to zero to skip every seventh point, starting
            // at index zero.
            let points: Vec<[f32; 4]> = (0..5000)
                .map(|i| {
                    let [x, z] = [37, 71].map(|n| (i * n % 25_013) as f32 / 256.0 - 48.0);
                    [x, z, 1.0, if i % 7 == 0 { 0.0 } else { 1.0 }]
                })
                .collect();
            let blocks = PointBlocks {
                origin: (middle / width).floor() * width,
                reach: 64.0,
                width,
            };
            let details = [SurveyDetail::Landforms, SurveyDetail::Slopes];
            let run = |detail, lookups: &CoverLookups| {
                survey_points_for(detail, &gpu, &world, blocks, &points, lookups)
            };

            // Compare each survey with its own fresh lookup, then check that
            // sharing a lookup gives identical results in either order.
            let [full, slopes] = details.map(|detail| run(detail, &CoverLookups::default()));
            for order in [details, [SurveyDetail::Slopes, SurveyDetail::Landforms]] {
                let shared = CoverLookups::default();
                for detail in order {
                    let alone = if detail == SurveyDetail::Slopes {
                        &slopes
                    } else {
                        &full
                    };
                    for (i, (a, b)) in run(detail, &shared).iter().zip(alone).enumerate() {
                        assert!(i % 7 == 0 || bytemuck::bytes_of(a) == bytemuck::bytes_of(b));
                    }
                }
            }

            for (i, (full, slopes)) in full.iter().zip(&slopes).enumerate() {
                if i % 7 == 0 {
                    continue;
                }
                assert_eq!(slopes.landform, AreaSample::UNLABELLED);
                let expected = AreaSample {
                    landform: AreaSample::UNLABELLED,
                    ..*full
                };
                assert_eq!(bytemuck::bytes_of(slopes), bytemuck::bytes_of(&expected));
                forms.insert(full.labels().landform);
            }
        }
    }
    assert!(forms.len() >= 2, "{forms:?}");
}

#[test]
#[should_panic(expected = "didn't measure landforms")]
fn a_landform_that_was_not_measured_cannot_be_read() {
    let sample = AreaSample {
        landform: AreaSample::UNLABELLED,
        ..bytemuck::Zeroable::zeroed()
    };
    sample.labels();
}

#[test]
#[ignore = "requires a compute adapter"]
fn a_grid_is_surveyed_as_its_points_are_one_by_one() {
    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::new(50.0, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });
    let world = Covered::new(world, 300.0, 30.0);

    // A 12 m offset spans 48, 24, 12 or 3 whole steps, keeping all eight
    // shape probes on the grid. Check both ground and cover junctions.
    let [side, depth] = [120, 50];
    let mut forms = std::collections::HashSet::new();
    let mut covers = std::collections::HashSet::new();
    let junctions = [world.world.junction_point(), world.meeting_point(3)];
    let steps = [0.25, 0.5, 1.0, 4.0];
    for (at, step) in junctions
        .iter()
        .flat_map(|&at| steps.map(|step| (at, step)))
    {
        let width = 8.0 * step;
        let middle = (at / width).round() * width;
        // Align the grid's blocks with the point survey's blocks. The first
        // full block starts at the second sample on each axis.
        let first = middle - f64::from(side / 2 + 5) * step;
        let grid = survey_area(&gpu, &world, first, step, [side, depth]);

        let spots: Vec<[f32; 4]> = (0..side * depth)
            .map(|i| {
                let at = DVec2::new(f64::from(i % side), f64::from(i / side)) * step;
                let p = first + at - middle;
                [p.x as f32, p.y as f32, 1.0, 1.0]
            })
            .collect();
        let blocks = PointBlocks {
            origin: middle,
            reach: f64::from(side) * step,
            width,
        };
        let points = survey_points(&gpu, &world, blocks, &spots, &CoverLookups::default());

        // Grid and point surveys can round heights differently. Near a
        // landform threshold, that can change the label.
        let mut differing = 0;
        for (a, b) in grid.iter().zip(&points) {
            assert!((a.height - b.height).abs() < 5.0e-4);
            let slopes = [a, b].map(|s| glam::Vec2::from(s.gradient));
            assert!(slopes[0].distance(slopes[1]) < 0.02, "{slopes:?}");
            assert_eq!(a.region, b.region);
            differing += usize::from(a.landform != b.landform);
            forms.insert(a.landform);
            covers.insert(a.region);
        }
        assert!(
            differing <= points.len() / 200,
            "{differing} labels differ at {step} m"
        );
    }
    assert!(
        forms.len() >= 3 && covers.len() >= 3,
        "{forms:?} {covers:?}"
    );
}

#[test]
#[ignore = "requires a compute adapter"]
fn blended_ground_is_labelled_as_its_terrain_alone() {
    use procgena_terrain::{Boundary, Elevation, Region, RegionId, TerrainGenerator};

    let gpu = setup();
    let mountains = builtin::options("mountains");
    let world = World::new(50.0, ElevationOptions::default(), {
        let mountains = mountains.clone();
        move |_| Ok(mountains.clone())
    });
    let world = Covered::new(world, 300.0, 30.0);
    // Blended ground has no rivers, so compare it with the terrain's bare land.
    let mut options = mountains;
    options.default_seed = SEED;
    options.features.rivers.density = 0.0;
    let elevation = Elevation::new(ElevationOptions::default(), SEED).unwrap();
    let alone = TerrainGenerator::new(options)
        .unwrap()
        .with_elevation(elevation)
        .build(
            Region {
                id: RegionId(1),
                boundary: Boundary::Unbounded,
                edges: Vec::new(),
                corners: Vec::new(),
            },
            &[],
        )
        .unwrap();

    let (step, side) = (16.0, 64);
    let first = world.world.border_point().floor() - 512.0;
    let samples = survey(&gpu, &world, first, step, side);
    let (d, q, g) = &gpu;
    let mut enc = d.create_command_encoder(&Default::default());
    let area = g
        .sample_area(&mut enc, &alone, first, step, side, side)
        .unwrap();
    q.submit([enc.finish()]);
    let expected: Vec<AreaSample> = bytemuck::cast_slice(&read(d, q, area.samples())).to_vec();
    let mut differing = 0;
    let mut forms = std::collections::HashSet::new();
    for (sample, expected) in samples.iter().zip(&expected) {
        // Slopes are differences over 1/16 m, so they magnify rounding.
        assert!((sample.height - expected.height).abs() < 5.0e-4);
        let slopes = [sample, expected].map(|s| glam::Vec2::from(s.gradient));
        assert!(slopes[0].distance(slopes[1]) < 0.02, "{slopes:?}");
        assert_eq!(sample.flags, 0);
        differing += usize::from(sample.landform != expected.landform);
        forms.insert(sample.landform);
    }
    // The two round differently, which can tip ground right at a threshold.
    assert!(
        differing <= samples.len() / 200,
        "{differing} labels differ"
    );
    assert!(forms.len() >= 3, "{forms:?}");
}

#[test]
#[ignore = "requires a compute adapter"]
fn cover_grows_only_where_its_region_is_listed() {
    let gpu = setup();
    let world = flat_cover(240.0);
    let (mut near_borders, mut mixed) = (0, 0);
    for (x, z) in [(-1, 0), (0, 0), (2, -3), (40, 17)] {
        // Query each square of the kilometre-wide area independently.
        let first = DVec2::new(f64::from(x), f64::from(z)) * 1024.0;
        let samples = survey(&gpu, &world, first, 4.0, 256);
        for square in 0..64 {
            let corner = [square % 8, square / 8].map(|n| n * 32);
            let min = first + DVec2::new(corner[0] as f64, corner[1] as f64) * 4.0;
            let listed = world.map.cover_near(&world, min, min + 124.0).unwrap();
            near_borders += usize::from(listed.len() > 1);
            for i in 0..32 * 32 {
                let at = (corner[1] + i / 32) * 256 + corner[0] + i % 32;
                let key = samples[at].region_key();
                assert!(listed.iter().any(|&(k, _)| k == key), "{key:?}");
                let p = min + DVec2::new((i % 32) as f64, (i / 32) as f64) * 4.0;
                mixed += usize::from(world.map.owner(p) != Ok(key));
            }
        }
    }
    assert!(near_borders > 20, "{near_borders} squares near a border");
    assert!(mixed > 1000, "{mixed} samples in a neighbour's patches");
}

#[test]
#[ignore = "requires a compute adapter"]
fn cover_that_hardly_mixes_follows_the_map() {
    // Alternate between 3 m and 1 m of cover reach.
    let gpu = setup();
    let world = flat_cover(3.0);
    let mut regions = std::collections::HashSet::new();
    let mut taken = BTreeMap::new();
    let mut check = |first: DVec2, step: f64| {
        let samples = survey(&gpu, &world, first, step, 256);
        let mut moved = 0;
        for (i, sample) in samples.iter().enumerate() {
            let p = first + DVec2::new((i % 256) as f64, (i / 256) as f64) * step;
            let (key, winner) = (world.map.owner(p).unwrap(), sample.region_key());
            regions.insert(key);
            if winner == key {
                continue;
            }

            // Allow 1 cm of rounding error when checking the owner's reach.
            moved += 1;
            let width = world.cover(winner).unwrap().width;
            *taken.entry(width as u32).or_insert(0) += 1;
            let mut around = (0..64 * 12).map(|n| {
                let turn = DVec2::from_angle(f64::from(n % 64) * std::f64::consts::TAU / 64.0);
                p + turn * (width + 0.01) * f64::from(n / 64 + 1) / 12.0
            });
            assert!(
                around.any(|at| world.map.owner(at) == Ok(winner)),
                "{p} is too far from {winner:?}"
            );
        }
        moved
    };

    // Expect differences only in a narrow strip along borders.
    let moved = check(DVec2::new(-1024.0, -512.0), 8.0);
    assert!(moved < 256 * 256 / 200, "{moved} spots moved");

    // Use the centre of a triangle with a different region at each vertex.
    let [across, down] = world.map.steps();
    let junction = world.meeting_point(3) + (across + down) / 3.0;
    check((junction - 32.0).floor(), 0.25);
    assert!(regions.len() >= 3, "{regions:?}");
    assert!(taken[&1] > 10 && taken[&3] > 10, "{taken:?}");
}

#[test]
#[ignore = "requires a compute adapter"]
fn cover_splits_a_tie_between_texels_as_the_map_does() {
    // A 32 m spacing along x gives an exactly representable midpoint.
    let mut world = World::new(50.0, level_elevation(), terrace);
    let options = RegionGraphOptions {
        size: 2048.0,
        ..RegionGraphOptions::default()
    };
    world.graph = RegionGraph::new(options, SEED).unwrap();
    let world = Covered::new(world, 1.0, 40.0);
    assert_eq!(world.map.steps()[0], DVec2::new(32.0, 0.0));

    // No patch claims these points. Check the map's tie-break with the
    // third texel matching each endpoint in turn.
    let gpu = setup();
    for (x, third) in [(-9520.0, 1), (4944.0, 0)] {
        let p = DVec2::new(x, 0.0);
        let texel = world.map.texel_at(p);
        assert_eq!(texel - texel.floor(), DVec2::new(0.5, 0.0));
        let cell = texel.floor().as_ivec2();
        let around = world.map.window(cell, cell + 1).unwrap();
        assert!(around[0] != around[1] && around[2] == around[third]);

        let samples = survey(&gpu, &world, p, 1.0, 8);
        assert_eq!(world.map.owner(p), Ok(around[0]));
        assert_eq!(samples[0].region_key(), around[0]);
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn claimed_points_are_those_a_survey_gives_the_region() {
    let gpu = setup();
    let (d, q, g) = &gpu;
    let blocks = PointBlocks {
        origin: DVec2::new(2048.0, -2048.0),
        reach: 500.0,
        width: 8.0,
    };
    let fixed: Vec<[i32; 2]> = (0..4096)
        .map(|i| {
            [
                i * 7919 % 256_000 - 128_000,
                i * 104_729 % 256_000 - 128_000,
            ]
        })
        .collect();
    let spots: Vec<[f32; 4]> = fixed
        .iter()
        .map(|&[x, z]| [x as f32 / 256.0, z as f32 / 256.0, 1.0, 1.0])
        .collect();
    let world = flat_cover(240.0);
    let lookups = CoverLookups::default();
    let surveyed = survey_points(&gpu, &world, blocks, &spots, &lookups);
    let owners: Vec<_> = surveyed.iter().map(AreaSample::region_key).collect();
    let mut regions = owners.clone();
    regions.sort();
    regions.dedup();
    assert!(regions.len() > 1);

    // Skip every third record and check that words surrounding the
    // coordinates and usage flag stay unchanged.
    let used = |i: usize| !i.is_multiple_of(3);
    let records: Vec<[u32; 5]> = fixed
        .iter()
        .enumerate()
        .map(|(i, &[x, z])| [77, 9 * u32::from(used(i)), x as u32, z as u32, 78])
        .collect();
    for &region in &regions {
        let buffer = wgpu::util::DeviceExt::create_buffer_init(
            d,
            &wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&records),
                usage: U::STORAGE | U::COPY_SRC,
            },
        );
        let claims = ClaimRecords {
            buffer: &buffer,
            count: records.len() as u32,
            stride: 5,
            at: 2,
            used: 1,
        };
        let mut enc = d.create_command_encoder(&Default::default());
        let mut pass = enc.begin_compute_pass(&Default::default());
        g.claim_points(&mut pass, &world, blocks, region, claims, &lookups)
            .unwrap();
        drop(pass);
        q.submit([enc.finish()]);

        let mut expected = records.clone();
        for (record, &owner) in expected.iter_mut().zip(&owners) {
            if owner != region {
                record[1] = 0;
            }
        }
        let left = read(d, q, &buffer);
        assert_eq!(
            bytemuck::cast_slice::<_, u32>(&left),
            expected.as_flattened()
        );
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn cover_is_the_same_whatever_the_request() {
    // Cross four cover map pages at the world origin.
    let gpu = setup();
    let world = flat_cover(240.0);
    let wide = survey(&gpu, &world, DVec2::splat(-512.0), 2.0, 512);
    let part = survey(&gpu, &world, DVec2::splat(-128.0), 2.0, 128);
    for (i, sample) in part.iter().enumerate() {
        let other = wide[(i / 128 + 192) * 512 + i % 128 + 192];
        assert_eq!(bytemuck::bytes_of(sample), bytemuck::bytes_of(&other));
    }
    assert!(part.iter().any(|s| s.region != part[0].region));
}
