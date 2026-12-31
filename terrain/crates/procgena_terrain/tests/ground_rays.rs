//! Rays and boxes against loaded canonical chunks, checked against the
//! ground heights the same chunks give.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DVec2, DVec3};
use procgena_terrain::tin::{
    GroundSurface, NotLoaded, ResidentTins, TinIndex, TinTolerance, build_chunk,
};
use procgena_terrain::{ChunkKey, ChunkSource, FeatureLevel, SurfacePoint};

/// Smooth hills, up to about 30 m.
struct Hills;

impl ChunkSource for Hills {
    fn surface(&self, p: DVec2, _: FeatureLevel) -> SurfacePoint {
        let height = 10.0
            + 12.0 * (p.x / 37.0).sin() * (p.y / 53.0).cos()
            + 8.0 * ((p.x + p.y) / 23.0).sin();
        SurfacePoint {
            height: height as f32,
            water: None,
        }
    }
    fn level(&self, _: FeatureLevel) -> FeatureLevel {
        FeatureLevel::FINEST
    }
    fn level_difference(&self, _: DVec2, _: DVec2, _: FeatureLevel) -> f32 {
        0.0
    }
}

fn load(keys: impl IntoIterator<Item = ChunkKey>) -> ResidentTins {
    let mut tins = ResidentTins::new();
    for key in keys {
        let chunk = build_chunk(&Hills, key, &TinTolerance::GENERAL).unwrap();
        tins.insert(Arc::new(TinIndex::new(Arc::new(chunk))));
    }
    tins
}

/// The level-0 chunks from (-2, -2) to (1, 1): 128 m either way.
fn patch() -> ResidentTins {
    load((-2..2).flat_map(|z| (-2..2).map(move |x| ChunkKey::new(x, z, 0))))
}

/// Numbers from 0 to 1, the same every run.
fn numbers(mut state: u64) -> impl FnMut() -> f64 {
    move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 32) as f64 / (1u64 << 32) as f64
    }
}

/// Checks the answer for one ray by walking along it: the ground is met at
/// the hit, and the ray stays on one side of it until then.
fn check(tins: &ResidentTins, origin: DVec3, direction: DVec3, length: f64) -> bool {
    let hit = tins.cast_ray(origin, direction, length).unwrap();
    let direction = direction.normalize();
    // Ground heights are for whole centimetres, so allow for the slope over
    // half of one.
    let close = 0.03;
    let over = |t: f64| {
        let p = origin + direction * t;
        p.y - tins.sample(DVec2::new(p.x, p.z)).unwrap().height
    };
    let end = hit.map_or(length, |h| h.distance);
    let side = over(0.0).signum();
    for i in 0..=400 {
        let gap = over(end * f64::from(i) / 400.0) * side;
        let at = origin + direction * (end * f64::from(i) / 400.0);
        assert!(
            gap > -close,
            "passed the ground at {at} by {gap}, hit {hit:?}"
        );
    }
    if let Some(hit) = hit {
        assert!(hit.distance <= length);
        assert!(over(hit.distance).abs() < close);
        assert!(hit.point.distance(origin + direction * hit.distance) < 1e-9);
        assert_eq!(hit.ground.height, hit.point.y);
        assert!(hit.ground.normal.y > 0.0);
        let at = DVec2::new(hit.point.x, hit.point.z);
        let chunk = tins.get(hit.ground.chunk).unwrap().chunk();
        let outside = hit.ground.chunk.distance_to(at);
        assert!(outside < 1e-5 && (hit.ground.triangle as usize) < chunk.triangles.len());
    }
    hit.is_some()
}

#[test]
fn rays_stop_at_the_first_ground_they_meet() {
    let tins = patch();
    let mut rng = numbers(3);
    let mut met = 0;
    for _ in 0..3000 {
        // From one random place to another, some of them underground.
        let mut place = || {
            DVec3::new(
                rng() * 250.0 - 125.0,
                rng() * 70.0 - 20.0,
                rng() * 250.0 - 125.0,
            )
        };
        let (a, b) = (place(), place());
        met += u32::from(check(&tins, a, b - a, a.distance(b)));
    }
    assert!((500..2900).contains(&met), "{met} rays met the ground");
}

#[test]
fn rays_never_slip_between_triangles_or_chunks() {
    let tins = patch();
    let down = DVec3::NEG_Y;
    let mut rng = numbers(5);

    // Straight down and up through every vertex and along every edge, and
    // slanting through them, chunk borders and corners included.
    for index in tins.iter() {
        let chunk = index.chunk();
        let at = |i: u32| {
            let v = chunk.vertices[i as usize];
            DVec3::new(v.x.to_m(), v.h.to_m(), v.z.to_m())
        };
        for t in &chunk.triangles {
            for k in 0..3 {
                let (a, b) = (at(t.0[k]), at(t.0[(k + 1) % 3]));
                let p = a.lerp(b, [0.0, 0.5, rng()][k]);
                let slant = DVec3::new(rng() - 0.5, -1.0 - rng(), rng() - 0.5).normalize();
                for direction in [down, DVec3::Y, slant] {
                    let from = p - direction * 40.0;
                    if tins.sample(DVec2::new(p.x, p.z)).is_none()
                        || tins.sample(DVec2::new(from.x, from.z)).is_none()
                    {
                        continue;
                    }
                    let hit = tins.cast_ray(from, direction, 41.0).unwrap();
                    let hit = hit.unwrap_or_else(|| panic!("{direction} slipped through at {p}"));
                    assert!(hit.distance < 40.0 + 1e-3);
                }
                // Straight down gives the ground's own height.
                let hit = tins.cast_ray(p + DVec3::Y, down, 2.0);
                if let Ok(Some(hit)) = hit {
                    assert!((hit.point.y - p.y).abs() < 1e-5);
                }
            }
        }
    }

    // Level rays running exactly along chunk borders, and through corners.
    for line in [-64.0, 0.0, 64.0] {
        for (from, along) in [
            (DVec3::new(line, 12.0, -127.0), DVec3::Z),
            (DVec3::new(-127.0, 12.0, line), DVec3::X),
            (DVec3::new(-120.0, 25.0, -120.0), DVec3::new(1.0, -0.1, 1.0)),
        ] {
            check(&tins, from, along, 250.0);
        }
    }
}

#[test]
fn rays_meet_the_coarse_ground_where_only_it_is_loaded() {
    // Level 0 on one side, level 1 on the other.
    let mut tins = load([ChunkKey::new(0, 0, 1)]);
    for z in 0..2 {
        for x in -2..0 {
            let chunk = build_chunk(&Hills, ChunkKey::new(x, z, 0), &TinTolerance::GENERAL);
            tins.insert(Arc::new(TinIndex::new(Arc::new(chunk.unwrap()))));
        }
    }
    let hit = |x: f64| {
        let from = DVec3::new(x, 100.0, 70.0);
        tins.cast_ray(from, DVec3::NEG_Y, 200.0).unwrap().unwrap()
    };
    assert_eq!(hit(-30.0).ground.chunk.level, 0);
    assert_eq!(hit(30.0).ground.chunk.level, 1);
    // Slanting across the border at x = 0. The two levels' heights step
    // there, and a ray may pass through the step, so leave those out.
    let mut rng = numbers(11);
    let mut checked = 0;
    for _ in 0..500 {
        let from = DVec3::new(-100.0, 35.0, 5.0 + 118.0 * rng());
        let to = DVec3::new(100.0, -5.0, 5.0 + 118.0 * rng());
        let border = from.midpoint(to);
        let height = |x: f64| tins.sample(DVec2::new(x, border.z)).unwrap().height;
        let (fine, coarse) = (height(-0.01), height(0.0));
        if (fine.min(coarse) - 0.05..fine.max(coarse) + 0.05).contains(&border.y) {
            continue;
        }
        assert!(check(&tins, from, to - from, from.distance(to)));
        checked += 1;
    }
    assert!(checked > 450, "only {checked} rays were checked");
}

#[test]
fn missing_ground_is_reported_and_never_taken_for_empty_space() {
    let tins = patch();
    let missing = |chunk| Err(NotLoaded { chunk });
    let from = DVec3::new(100.0, 60.0, 10.0);

    // Past the loaded ground, high over it.
    let past = ChunkKey::new(2, 0, 0);
    assert_eq!(tins.cast_ray(from, DVec3::X, 100.0), missing(past));
    // The same ray stopping short, one that meets ground first, and one
    // that goes straight up for ever.
    assert_eq!(tins.cast_ray(from, DVec3::X, 20.0), Ok(None));
    let steep = DVec3::new(0.2, -1.0, 0.0);
    assert!(tins.cast_ray(from, steep, 1000.0).unwrap().is_some());
    assert_eq!(tins.cast_ray(from, DVec3::Y, f64::INFINITY), Ok(None));
    // From outside, and with nothing loaded.
    let away = DVec3::new(-500.0, 60.0, 10.0);
    let there = ChunkKey::new(-8, 0, 0);
    assert_eq!(tins.cast_ray(away, DVec3::X, 1.0), missing(there));
    let origin = ChunkKey::new(0, 0, 0);
    let nothing = ResidentTins::new();
    assert_eq!(
        nothing.cast_ray(DVec3::ONE, DVec3::NEG_Y, 1.0),
        missing(origin)
    );

    // A box reaching past the loaded ground.
    let (lo, hi) = (DVec2::new(120.0, 0.0), DVec2::new(130.0, 5.0));
    let past = Err(NotLoaded { chunk: past });
    assert_eq!(tins.triangles_within(lo, hi), past);
}

#[test]
fn a_point_belongs_to_the_chunk_its_exact_position_is_in() {
    let tins = patch();
    // Either side of borders at positive and negative places, by less than
    // the centimetre that positions are rounded to.
    for border in [-64.0, 0.0, 64.0] {
        for off in [-0.0099, -0.004, -1e-7, 0.0, 1e-7, 0.004, 0.0099] {
            let across = border + off;
            for p in [DVec2::new(across, 7.0), DVec2::new(7.0, across)] {
                let chunk = ChunkKey::containing(p, 0);
                let sample = tins.sample(p).unwrap();
                assert_eq!(sample.chunk, chunk, "at {p}");
                assert_eq!(tins.sample_batch(&[p]), [Some(sample)], "at {p}");
                let from = DVec3::new(p.x, 100.0, p.y);
                let hit = tins.cast_ray(from, DVec3::NEG_Y, 200.0).unwrap();
                assert_eq!(hit.unwrap().ground.chunk, chunk, "at {p}");

                // That chunk alone answers there, and no other does.
                let mut alone = ResidentTins::new();
                alone.insert(tins.get(chunk).unwrap().clone());
                assert_eq!(alone.sample(p), Some(sample), "at {p}");
            }
        }
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let p = DVec2::new(bad, 7.0);
        assert_eq!(tins.sample(p), None);
        assert_eq!(tins.sample_batch(&[p]), [None]);
    }
}

#[test]
fn a_box_ending_on_a_border_gets_the_triangles_of_both_sides() {
    let tins = patch();
    let chunks = |lo: DVec2, hi: DVec2| {
        let triangles = tins.triangles_within(lo, hi).unwrap();
        triangles.iter().map(|t| t.chunk).collect::<BTreeSet<_>>()
    };
    let (west, east) = (ChunkKey::new(-1, 0, 0), ChunkKey::new(0, 0, 0));
    let both = BTreeSet::from([west, east]);
    let at = |x: f64, z: f64| DVec2::new(x, z);
    assert_eq!(chunks(at(-5.0, 10.0), at(0.0, 20.0)), both);
    assert_eq!(chunks(at(0.0, 10.0), at(5.0, 20.0)), both);
    assert_eq!(chunks(at(0.0, 10.0), at(0.0, 10.0)), both);
    assert_eq!(chunks(at(-1e-9, 10.0), at(-1e-9, 10.0)).len(), 1);

    // On the low side of the loaded ground nothing in the box is missing.
    // On its high side, the border belongs to a chunk that isn't loaded.
    let low = tins.triangles_within(at(-128.0, 10.0), at(-120.0, 20.0));
    assert!(!low.unwrap().is_empty());
    let chunk = ChunkKey::new(2, 0, 0);
    let high = tins.triangles_within(at(120.0, 10.0), at(128.0, 20.0));
    assert_eq!(high, Err(NotLoaded { chunk }));
}

#[test]
fn a_box_gets_every_triangle_that_could_touch_it() {
    let tins = patch();
    let mut rng = numbers(9);
    let mut boxes: Vec<(DVec2, DVec2)> = (0..200)
        .map(|_| {
            let lo = DVec2::new(rng() * 200.0 - 128.0, rng() * 200.0 - 128.0);
            (lo, lo + DVec2::new(rng(), rng()) * 50.0)
        })
        .collect();
    // Then the same boxes with their corners moved to whole 8 m, chunk
    // borders among them.
    let snap = |p: DVec2| (p / 8.0).round() * 8.0;
    boxes.extend_from_within(..);
    for (lo, hi) in &mut boxes[200..] {
        (*lo, *hi) = (snap(*lo), snap(*hi));
    }
    for (lo, hi) in boxes {
        let found = tins.triangles_within(lo, hi).unwrap();

        // Every triangle of every chunk, by its bounds.
        let mut expected = Vec::new();
        for index in tins.iter() {
            let chunk = index.chunk();
            for (t, triangle) in chunk.triangles.iter().enumerate() {
                let corners = triangle.0.map(|i| {
                    let v = chunk.vertices[i as usize];
                    DVec3::new(v.x.to_m(), v.h.to_m(), v.z.to_m())
                });
                let reach = |axis: usize, lo: f64, hi: f64| {
                    corners.iter().any(|c| c[axis] <= hi) && corners.iter().any(|c| c[axis] >= lo)
                };
                if reach(0, lo.x, hi.x) && reach(2, lo.y, hi.y) {
                    expected.push((chunk.key, t as u32, corners));
                }
            }
        }
        assert_eq!(found.len(), expected.len(), "{lo} to {hi}");
        for (triangle, (chunk, t, corners)) in found.iter().zip(expected) {
            assert_eq!((triangle.chunk, triangle.triangle), (chunk, t));
            for (a, b) in triangle.corners.iter().zip(corners) {
                assert!(a.distance(b) < 1e-9);
            }
        }
    }
}
