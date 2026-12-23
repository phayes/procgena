//! `WorldTerrain`: which region holds each point, where regions' borders
//! run, each region's settings, and the settings a world refuses.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{DVec2, IVec2};
use procgena_terrain::lookup::BlendSource;
use procgena_terrain::{
    BorderWarp, Elevation, OptionsError, RegionGraph, RegionId, RegionKey, TerrainOptions,
    WorldError, WorldScale, WorldTerrain, WorldTerrainOptions, fixtures,
};

/// Medium-scale plains in regions with an even id, mountains in the rest.
fn source(region: RegionId, _: DVec2, _: &Elevation) -> TerrainOptions {
    if region.0.is_multiple_of(2) {
        fixtures::plains_medium().terrain.clone()
    } else {
        fixtures::mountains_medium().terrain.clone()
    }
}

/// A medium-scale world with strongly bent borders, with jittered regions
/// and with lattice regions.
fn worlds() -> [WorldTerrain; 2] {
    let world = || {
        let mut options = WorldTerrainOptions {
            seed: 7,
            ..fixtures::world_medium()
        };
        options.regions.warp = BorderWarp {
            amplitude: 200.0,
            wavelength: 1600.0,
            ..BorderWarp::default()
        };
        WorldTerrain::new(options, Arc::new(source)).unwrap()
    };
    [world(), world().with_lattice_regions()]
}

/// Whether `p` lies inside the closed loop `points`.
fn inside(points: &[DVec2], p: DVec2) -> bool {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    let crossed = ends.filter(|(a, b)| {
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
    });
    crossed.count() % 2 == 1
}

#[test]
fn every_point_belongs_to_the_region_whose_outline_holds_it() {
    for world in worlds() {
        let mut outlines = HashMap::new();
        let (mut checked, mut bent) = (0, 0);
        for k in 0..20_000 {
            let p = DVec2::from_angle(f64::from(k) * 2.4) * (f64::from(k) * 0.9);
            let region = world.region_at(p);
            assert_eq!(world.find_region(p), Some(region));

            // Skip points closer to the border than the outline is exact.
            let sides = outlines
                .entry(region)
                .or_insert_with(|| world.outline(region, 20.0).unwrap());
            let border: Vec<DVec2> = sides.iter().flat_map(|s| s.line.iter().copied()).collect();
            if border.iter().any(|q| q.distance(p) < 25.0) {
                continue;
            }
            assert!(inside(&border, p), "{p} is outside {region:?}'s outline");
            checked += 1;

            // Bent borders give some points to another region than the one
            // with the nearest site.
            let near = |id: RegionId| world.site(id).distance(p);
            bent += usize::from(
                sides
                    .iter()
                    .any(|side| near(side.neighbour.id()) < near(region)),
            );
        }
        assert!(
            checked > 15_000 && bent > 10,
            "{checked} checked, {bent} bent"
        );
    }
}

#[test]
fn only_points_within_the_graph_have_a_region() {
    let [world, _] = worlds();
    for p in [
        DVec2::splat(1.0e15),
        DVec2::new(0.0, -1.0e300),
        DVec2::splat(f64::NAN),
        DVec2::splat(f64::INFINITY),
    ] {
        assert_eq!(world.find_region(p), None, "{p}");
    }
}

#[test]
#[should_panic(expected = "no region holds")]
fn a_point_without_a_region_is_refused() {
    let [world, _] = worlds();
    world.region_at(DVec2::splat(f64::NAN));
}

#[test]
fn each_region_has_its_sources_settings_in_any_order() {
    let [world, _] = worlds();
    let [other, _] = worlds();
    let regions: Vec<RegionId> = (0..64)
        .map(|i| RegionKey(IVec2::new(i % 8 - 4, i / 8 - 4)).id())
        .collect();
    let given: Vec<_> = regions.iter().map(|&r| world.terrain_options(r)).collect();
    for (&region, given) in regions.iter().zip(&given).rev() {
        assert_eq!(&other.terrain_options(region), given);
        let mut expected = source(region, world.site(region), world.elevation());
        expected.default_seed = 7;
        assert_eq!(given.as_ref(), Ok(&expected));
    }
}

#[test]
fn a_world_blends_at_its_own_scale() {
    let scale = |options| {
        let world = WorldTerrain::new(options, Arc::new(source)).unwrap();
        BlendSource::scale(&world)
    };
    assert_eq!(scale(WorldTerrainOptions::default()), WorldScale::default());
    let medium = fixtures::world_medium();
    assert_ne!(medium.scale, WorldScale::default());
    assert_eq!(scale(medium.clone()), medium.scale);
}

#[test]
fn a_region_with_invalid_settings_is_an_error() {
    let bad = RegionKey(IVec2::new(2, -1)).id();
    let source = move |region: RegionId, site: DVec2, elevation: &Elevation| {
        let mut options = source(region, site, elevation);
        if region == bad {
            options.edges.margin = f32::NAN;
        }
        options
    };
    let world = WorldTerrain::new(fixtures::world_medium(), Arc::new(source)).unwrap();
    let error = WorldError::Options(
        bad,
        OptionsError::NotFinite {
            field: "edges.margin",
        },
    );
    assert_eq!(world.terrain_options(bad), Err(error));
    let beside = RegionKey(IVec2::new(3, -1)).id();
    assert!(world.terrain_options(beside).is_ok());
}

#[test]
fn invalid_settings_are_refused() {
    let new = |options| WorldTerrain::new(options, Arc::new(source)).map(|_| ());
    let base = fixtures::world_medium();
    let mut regions = base.regions;
    regions.warp = BorderWarp {
        amplitude: 100.0,
        wavelength: 10.0,
        ..BorderWarp::default()
    };
    assert!(RegionGraph::new(regions, 0).is_err());
    assert!(matches!(
        new(WorldTerrainOptions {
            regions,
            ..base.clone()
        }),
        Err(WorldError::Regions(_))
    ));
    let mut elevation = base.elevation.clone();
    elevation.max_slope = 0.0;
    elevation.tilt = DVec2::new(0.1, 0.0);
    assert!(matches!(
        new(WorldTerrainOptions {
            elevation,
            ..base.clone()
        }),
        Err(WorldError::Elevation(_))
    ));
    let mut tin = base.tin;
    tin.general.height = 0.0;
    assert_eq!(
        new(WorldTerrainOptions {
            tin,
            ..base.clone()
        }),
        Err(WorldError::Tin)
    );
    let scale = WorldScale {
        horizontal: 0.0,
        vertical: 1.0,
    };
    assert_eq!(
        new(WorldTerrainOptions { scale, ..base }),
        Err(WorldError::Scale(scale))
    );
}
