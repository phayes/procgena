//! GPU tests for ground heights within regions, across borders and at
//! junctions where several regions meet.

mod builtin;

use futures_lite::future::block_on;
use glam::DVec2;
use procgena_terrain::lookup::{self, BlendSource, Candidate, Warp};
use procgena_terrain::{
    BorderWarp, ChunkKey, ElevationOptions, RegionGraph, RegionGraphOptions, RegionKey,
    TerrainOptions,
};
use procgena_terrain_gpu::{Generator, Grid, Source};
use wgpu::{Buffer, BufferUsages as U, Device, Queue};

const SEED: u32 = 2718;

type Gpu = (Device, Queue, Generator);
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

/// Lists candidates within `radius` metres of `centre` using the supplied
/// blend widths and the graph's spacing limit.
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
        let options = RegionGraphOptions {
            warp: BorderWarp {
                amplitude,
                wavelength: 400.0,
            },
            ..RegionGraphOptions::default()
        };
        Self {
            graph: RegionGraph::new(options, SEED).unwrap(),
            elevation,
            terrain,
        }
    }

    fn warp(&self) -> Warp {
        Warp::new(SEED, &self.graph.options().warp).unwrap()
    }

    /// Returns the configured blend width in metres for region `key`.
    fn width(&self, key: RegionKey) -> f64 {
        f64::from((self.terrain)(key).unwrap().edges.blend)
    }

    /// Returns the candidates and their weights at `p` after applying the
    /// border warp. Includes candidates with zero weight.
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

    /// Finds the first point whose region weights satisfy `wanted`. Searches a
    /// 3 km square around [`border_point`](Self::border_point) in 20 m steps
    /// and panics if no point matches.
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

    /// Finds a point where at least three regions each contribute more than
    /// 20% of the blend. Panics if the search finds none.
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

/// Selects a flat terrain's height and blend width in metres by [`kind`].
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

/// Gives two kinds the same low ground and raises the third by 300 m.
fn plateau(key: RegionKey) -> Result<TerrainOptions, String> {
    Ok(level(key, [0.0, 0.0, 300.0], [100.0, 150.0, 250.0]))
}

/// Sets all three kinds to a flat 300 m. Vary the blend width and the
/// wavelength and roughness of hills with zero height.
fn one_ground_written_three_ways(key: RegionKey) -> Result<TerrainOptions, String> {
    let mut t = level(key, [300.0; 3], [100.0, 150.0, 400.0]);
    t.base.hills.wavelength = [90.0, 150.0, 260.0][kind(key)];
    t.base.hills.roughness = [0.3, 0.5, 0.6][kind(key)];
    Ok(t)
}

/// Gives all three kinds identical rolling ground despite different blend
/// widths, extra zero-weight octaves and signed zeros for erosion.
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

/// Samples a `width` × `depth` grid from `first` at `step` metre intervals and
/// checks that every ground height is finite.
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

    // Sample the same area with all three recipes and then with each recipe
    // alone.
    let (step, side) = (4.0, 256);
    let first = mixed.border_point() - DVec2::splat(0.5 * step * f64::from(side));
    let blended = area(&gpu, &mixed, first, step, side, side);
    let alone = recipes.map(|recipe| {
        let world = World::new(50.0, ElevationOptions::default(), move |_| {
            Ok(recipe.clone())
        });
        area(&gpu, &world, first, step, side, side)
    });

    // Require an exact match where only one region can contribute within 5 m
    // of the shifted lookup point.
    let warp = mixed.warp();
    let width = |key| mixed.width(key);
    let (mut inside, mut beside_another) = ([0; 3], 0);
    for (i, &found) in blended.iter().enumerate() {
        let (x, z) = (i as u32 % side, i as u32 / side);
        let p = first + DVec2::new(x.into(), z.into()) * step;
        let at = p + warp.displacement(p);
        let near = listed(&mixed.graph, at, 5.0, width);
        let mut live = near.iter().filter(|c| c.possibly_live);
        let (Some(owner), None) = (live.next(), live.next()) else {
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

        // Count samples where other terrains could contribute elsewhere in the
        // block. Match the shader's seven-sample offset.
        let (column, row) = (x + 7, z + 7);
        let block = DVec2::new(f64::from(column / 8), f64::from(row / 8));
        let centre = first + step + (block - 1.0) * (8.0 * step) + 4.0 * step;
        let reach = 4.0 * std::f64::consts::SQRT_2 * step + warp.amplitude();
        let kinds: std::collections::BTreeSet<usize> = listed(&mixed.graph, centre, reach, width)
            .iter()
            .filter(|c| c.possibly_live)
            .map(|c| kind(c.key))
            .collect();
        beside_another += usize::from(kinds.len() > 1);
    }
    // Check coverage of two interiors, possible blends and single-terrain
    // samples in blocks with several terrains.
    assert!(
        inside.iter().filter(|&&n| n > 2000).count() >= 2,
        "{inside:?} samples inside each terrain"
    );
    assert!(inside.iter().sum::<usize>() < blended.len() - 2000);
    assert!(beside_another > 500, "{beside_another} samples");
}

/// Compares GPU heights with the weighted heights of flat regions near a
/// junction. Returns the largest error in metres and the counts of samples
/// with at least two and at least three contributing regions.
fn against_the_lookup(terrain: Terrain, amplitude: f64) -> (f64, usize, usize) {
    let gpu = setup();
    let world = World::new(amplitude, level_elevation(), terrain);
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
    // Test distinct and shared heights with both straight and warped borders.
    for (terrain, name) in [(terrace as Terrain, "terraces"), (plateau, "a plateau")] {
        for amplitude in [0.0, 50.0] {
            let (worst, two, three) = against_the_lookup(terrain, amplitude);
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
    // Changing inactive hill settings must preserve the exact 300 m height.
    let world = World::new(50.0, level_elevation(), one_ground_written_three_ways);
    let first = world.junction_point() - DVec2::splat(256.0);
    let heights = area(&gpu, &world, first, 2.0, 256, 256);
    assert!(heights.iter().all(|h| h.to_bits() == 300f32.to_bits()));

    // Compare three equivalent rolling terrains with the first one used
    // everywhere. Every height must match bit for bit.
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

/// Samples a square of side `side` metres from `first` every `step` metres.
/// Returns the largest changes in height and slope along rows or columns.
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
    // Sample a junction at two spacings. On smooth ground, differences in both
    // height and slope shrink as samples move closer together.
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
    // Check that the rise towards the higher region stays smooth across the
    // border between two regions of equal height.
    let world = World::new(50.0, level_elevation(), plateau);
    let of = |shares: &[(Candidate, f64)], k: usize| -> f64 {
        shares
            .iter()
            .filter(|(c, _)| kind(c.key) == k)
            .map(|(_, w)| w)
            .sum()
    };

    // Start where the two low kinds have similar weights and the higher kind
    // still contributes substantially.
    let near = world.point_where(|shares| {
        let (a, b, high) = (of(shares, 0), of(shares, 1), of(shares, 2));
        a > high && b > high && (a - b).abs() < 0.05 && (0.15..0.3).contains(&high)
    });

    // Bisect the interval between opposite sides of the border to find where
    // the two low kinds contribute equally.
    let site = |k: usize| {
        let shares = world.shares(near);
        let (region, _) = shares
            .iter()
            .filter(|(c, _)| kind(c.key) == k)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        region.site
    };
    let across = (site(0) - site(1)).normalize();
    let lean = |t: f64| {
        let shares = world.shares(near + across * t);
        of(&shares, 0) - of(&shares, 1)
    };
    let (mut low, mut high) = (-40.0, 40.0);
    assert!(lean(low) < 0.0 && lean(high) > 0.0);
    for _ in 0..40 {
        let middle = 0.5 * (low + high);
        if lean(middle) < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let on_border = near + across * (0.5 * (low + high));
    let third = of(&world.shares(on_border), 2);
    assert!((0.1..0.4).contains(&third), "the third region has {third}");

    // Check that the sample square extends to both sides of the border.
    assert!(lean(0.5 * (low + high) + 8.0) > 0.0 && lean(0.5 * (low + high) - 8.0) < 0.0);
    let first = on_border - DVec2::splat(16.0);
    let (_, coarse) = largest_steps(&gpu, &world, first, 32.0, 0.5);
    let (_, fine) = largest_steps(&gpu, &world, first, 32.0, 0.125);
    // A smooth rise should show smaller changes in slope at finer spacing.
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

#[test]
#[ignore = "requires a compute adapter"]
fn a_point_is_the_same_whichever_request_samples_it() {
    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);
    let world = World::new(50.0, ElevationOptions::default(), move |key| {
        Ok(recipes[kind(key)].clone())
    });

    // Sample the junction alone and at the end of two long strips. Keep the
    // blocks aligned while changing the order in which regions are
    // encountered.
    let junction = world.junction_point().floor();
    let first = junction - DVec2::splat(64.0);
    let alone = area(&gpu, &world, first, 1.0, 128, 128);
    for (shift, name) in [
        (DVec2::new(4096.0, 0.0), "west"),
        (DVec2::new(0.0, 4096.0), "north"),
    ] {
        let (columns, rows) = (128 + shift.x as u32, 128 + shift.y as u32);
        let strip = area(&gpu, &world, first - shift, 1.0, columns, rows);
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
fn a_world_terrain_blends_as_its_parts_do() {
    use procgena_terrain::{Elevation, RegionId, WorldTerrain, WorldTerrainOptions};

    let gpu = setup();
    let recipes = ["plains", "mountains", "dunes"].map(builtin::options);

    // The same regions, seed, elevation and terrains, given once as a
    // `WorldTerrain` and once piece by piece.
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

    // Check both a failed terrain lookup and invalid terrain settings.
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

    // Reject zero spacing and an empty grid.
    let world = World::new(50.0, ElevationOptions::default(), terrace);
    for (step, width) in [(0.0, 8), (1.0, 0)] {
        let area = g.sample_blended_area(&mut enc, &world, DVec2::ZERO, step, width, 8);
        assert!(area.is_err());
    }

    // For this World, levels through 8 have sample spacing up to 256 m. Check
    // that coarser levels fail at each location.
    for (x, z) in [(0, 0), (-3, 7), (1000, -2000)] {
        for level in 0..=10 {
            let chunk = Grid::single(ChunkKey::new(x, z, level));
            match g.sample_blended(&mut enc, chunk, &world) {
                Ok(_) => assert!(level <= 8, "level {level} at ({x}, {z})"),
                Err(error) => {
                    assert!(level > 8, "level {level} at ({x}, {z}): {error}");
                    assert!(error.contains("too far apart"), "{error}");
                }
            }
        }
    }

    // The spacing limit applies even to a single point.
    let error = g
        .sample_blended_area(&mut enc, &world, DVec2::ZERO, 20_000.0, 1, 1)
        .err()
        .unwrap();
    assert!(error.contains("too far apart"), "{error}");

    // The search for this chunk exceeds the graph's region key range.
    let far = Grid::single(ChunkKey::new(1 << 40, 0, 0));
    let error = g.sample_blended(&mut enc, far, &world).err().unwrap();
    assert!(error.contains("beyond the regions"), "{error}");
}
