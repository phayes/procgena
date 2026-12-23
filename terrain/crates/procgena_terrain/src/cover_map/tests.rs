use super::*;
use crate::graph::RegionGraphOptions;
use procgena_core::Rng;

const SEED: u32 = 7;

fn graph() -> RegionGraph {
    RegionGraph::new(RegionGraphOptions::default(), SEED).unwrap()
}

fn map() -> CoverMap {
    CoverMap::new(&graph(), SEED)
}

fn uniform(rng: &mut Rng, reach: f64) -> f64 {
    (f64::from(rng.next_f32()) * 2.0 - 1.0) * reach
}

/// Picks a point within `reach` metres of zero on each axis.
fn spot(rng: &mut Rng, reach: f64) -> DVec2 {
    DVec2::new(uniform(rng, reach), uniform(rng, reach))
}

/// Iterates over a `side` × `side` square with x varying fastest.
fn cells(side: i32) -> impl Iterator<Item = IVec2> {
    (0..side).flat_map(move |z| (0..side).map(move |x| IVec2::new(x, z)))
}

#[test]
fn a_page_is_the_same_whatever_was_read_before_it() {
    let pages: Vec<_> = cells(5).map(|at| at - 2).collect();
    let (forwards, backwards) = (map(), map());
    let read = |map: &CoverMap, at: IVec2| map.page(at).unwrap();
    let first: Vec<_> = pages.iter().map(|&at| read(&forwards, at)).collect();
    for (&at, page) in pages.iter().zip(&first).rev() {
        assert_eq!(&read(&backwards, at), page, "{at}");
    }

    // Compare concurrent reads with a fresh read after clearing the cache.
    forwards.clear();
    std::thread::scope(|scope| {
        for skip in 0..4 {
            let (pages, first, forwards) = (&pages, &first, &forwards);
            scope.spawn(move || {
                for i in (0..pages.len()).map(|i| (i * 7 + skip * 5) % pages.len()) {
                    assert_eq!(read(forwards, pages[i]), first[i]);
                }
            });
        }
    });

    // Changing the seed should change the map.
    let other = CoverMap::new(&graph(), SEED + 1);
    let mut both = pages.iter().zip(&first);
    assert!(both.any(|(&at, page)| read(&other, at) != *page));
}

#[test]
fn a_window_reads_the_same_texels_across_pages() {
    let mut rng = Rng::new(3);
    let map = map();
    let whole = map.window(IVec2::splat(-150), IVec2::splat(150)).unwrap();
    for _ in 0..50 {
        let at = |rng: &mut Rng| spot(rng, 149.0).round().as_ivec2();
        let (a, b) = (at(&mut rng), at(&mut rng));
        let (min, max) = (a.min(b), a.max(b));
        let part = map.window(min, max).unwrap();
        let mut keys = part.iter();
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                let expected = whole[((z + 150) * 301 + x + 150) as usize];
                assert_eq!(*keys.next().unwrap(), expected);
            }
        }
        assert!(keys.next().is_none());
    }
}

/// Counts connected pieces per region in a `side` × `side` grid of `keys`.
/// Follow triangle edges between texels. Skip regions touching the rim
/// because they may connect outside the grid.
fn pieces(keys: &[RegionKey], side: i32) -> BTreeMap<RegionKey, usize> {
    let index = |p: IVec2| (p.y * side + p.x) as usize;
    let mut seen = vec![false; keys.len()];
    let mut pieces = BTreeMap::new();
    let mut cut = std::collections::BTreeSet::new();
    for start in cells(side) {
        if seen[index(start)] {
            continue;
        }
        let key = keys[index(start)];
        *pieces.entry(key).or_insert(0) += 1;
        seen[index(start)] = true;
        let mut open = vec![start];
        while let Some(p) = open.pop() {
            if p.min_element() == 0 || p.max_element() == side - 1 {
                cut.insert(key);
            }
            for by in [
                IVec2::X,
                IVec2::Y,
                IVec2::new(1, -1),
                -IVec2::X,
                -IVec2::Y,
                IVec2::new(-1, 1),
            ] {
                let next = p + by;
                let within = next.min_element() >= 0 && next.max_element() < side;
                if within && !seen[index(next)] && keys[index(next)] == key {
                    seen[index(next)] = true;
                    open.push(next);
                }
            }
        }
    }
    pieces.retain(|key, _| !cut.contains(key));
    pieces
}

#[test]
fn every_region_stays_in_one_piece() {
    // Vary site positions from regular spacing to maximum jitter.
    for (seed, jitter) in (0..6).map(|seed| (seed, [0.0, 0.25, 0.8][seed as usize % 3])) {
        let options = RegionGraphOptions {
            jitter,
            ..RegionGraphOptions::default()
        };
        let map = CoverMap::new(&RegionGraph::new(options, seed).unwrap(), seed);
        let keys = map.window(IVec2::splat(-420), IVec2::splat(420)).unwrap();
        let pieces = pieces(&keys, 841);
        assert!(pieces.len() > 60, "{} regions", pieces.len());
        for (key, count) in pieces {
            assert_eq!(count, 1, "{key:?} with seed {seed}");
        }
    }

    // A diagonal without a triangle edge must leave two separate pieces.
    let [a, b] = [0, 1].map(|x| RegionKey(IVec2::new(x, 0)));
    let mut keys = vec![b; 25];
    (keys[6], keys[12], keys[13]) = (a, a, a);
    assert_eq!(pieces(&keys, 5), BTreeMap::from([(a, 2)]));
}

#[test]
fn a_point_belongs_to_a_texel_near_it() {
    let mut rng = Rng::new(5);
    let map = map();
    let [x, z] = map.steps();
    for _ in 0..2000 {
        let p = spot(&mut rng, 2.0e4);
        let key = map.owner(p).unwrap();
        let near = map.near(p, p, 0.0).unwrap();
        assert!(near[&key] <= map.blur(), "{p}");
    }

    // Looking up a texel's exact position must return its region.
    for cell in cells(40).map(|cell| cell - 20) {
        let p = x * f64::from(cell.x) + z * f64::from(cell.y);
        assert_eq!(map.owner(p).unwrap(), map.window(cell, cell).unwrap()[0]);
    }
}

#[test]
fn every_region_near_an_area_is_listed_with_its_distance() {
    let mut rng = Rng::new(6);
    let map = map();
    for _ in 0..180 {
        let centre = spot(&mut rng, 2.0e4);
        let half = DVec2::new(uniform(&mut rng, 90.0), uniform(&mut rng, 90.0)).abs();
        let reach = [0.0, 40.0, 240.0, 1000.0][(rng.next_f32() * 4.0) as usize % 4];
        let near = map.near(centre - half, centre + half, reach).unwrap();
        for _ in 0..200 {
            let inside = centre + spot(&mut rng, 1.0) * half;
            let turn = DVec2::from_angle(uniform(&mut rng, std::f64::consts::PI));
            let length = reach * f64::from(rng.next_f32());
            let key = map.owner(inside + turn * length).unwrap();
            assert!(near[&key] <= length + map.blur() + 1.0e-6);
        }
    }
}

#[test]
fn a_coarser_map_differs_only_along_borders() {
    let map = map();
    let texel = map.steps()[0].x;
    assert_eq!(map.coarser(0.1 * texel).steps(), map.steps());

    let coarse = map.coarser(5.0 * texel);
    assert_eq!(coarse.steps(), map.steps().map(|step| step * 4.0));
    let texels = coarse.window(IVec2::splat(-60), IVec2::splat(60)).unwrap();
    let full = map.window(IVec2::splat(-240), IVec2::splat(240)).unwrap();
    for (cell, key) in cells(121).zip(texels) {
        assert_eq!(full[((cell.y * 481 + cell.x) * 4) as usize], key);
    }

    // Only coarse triangles spanning a border can change ownership.
    let mut rng = Rng::new(8);
    let mut moved = 0;
    for _ in 0..5000 {
        let p = spot(&mut rng, 1.0e4);
        if map.owner(p) == coarse.owner(p) {
            continue;
        }
        moved += 1;
        let cell = coarse.texel_at(p).floor().as_ivec2();
        let around = coarse.window(cell, cell + 1).unwrap();
        assert!(around.iter().any(|&key| key != around[0]), "{p}");
    }
    assert!((10..1000).contains(&moved), "{moved} points moved");
}

#[test]
fn an_area_too_large_to_read_is_an_error() {
    let map = map();
    let far = DVec2::splat(1.0e6);
    assert_eq!(map.near(-far, far, 0.0), Err(CoverMapError::TooLarge));
    for furthest in [1 << 20, 1 << 30] {
        let corner = IVec2::splat(furthest);
        assert_eq!(map.window(-corner, corner), Err(CoverMapError::TooLarge));
    }
}

#[test]
fn ground_out_of_range_is_an_error() {
    let map = map();
    for p in [DVec2::splat(1.0e300), DVec2::splat(f64::NAN)] {
        assert_eq!(map.owner(p), Err(CoverMapError::OutOfRange));
        assert_eq!(map.near(p, p, 10.0), Err(CoverMapError::OutOfRange));
    }
    // One bad coordinate is enough.
    let bad = DVec2::new(f64::NAN, 0.0);
    for (min, max) in [(bad, DVec2::ONE), (DVec2::ZERO, bad)] {
        assert_eq!(map.near(min, max, 10.0), Err(CoverMapError::OutOfRange));
    }
    let (min, max) = (IVec2::splat(i32::MIN), IVec2::splat(i32::MAX));
    for (min, max) in [(min, max), (IVec2::ZERO, max), (max, max)] {
        assert_eq!(map.window(min, max), Err(CoverMapError::OutOfRange));
    }
}
