//! Local base elevation, dryland ridges and the shore at zero metres.
mod builtin;

use glam::DVec2;
use procgena_terrain::{Elevation, ElevationOptions, TerrainGenerator, TerrainRecipe};

#[test]
fn local_base_elevation_adds_to_the_world_field() {
    let mut e = ElevationOptions::default();
    e.continents.height = 0.;
    e.uplift.height = 0.;
    e.tilt = DVec2::new(0.01, 0.);
    let elevation = Elevation::new(e, 9).unwrap();
    let mut options = builtin::recipe("plains").terrain.clone();
    options.base.swells.height = 0.;
    options.base.hills.height = 0.;
    for (base, expected) in [(-32., -25.), (0., 7.), (28., 35.)] {
        options.base.elevation = base;
        let generator = TerrainGenerator::new(options.clone())
            .unwrap()
            .with_elevation(elevation.clone());
        assert_eq!(generator.natural_height(DVec2::new(700., 0.)), expected);
        assert_eq!(generator.natural_height(DVec2::new(-700., 0.)), base - 7.);
    }
}

#[test]
fn island_shore_and_ocean_depths_are_distinct() {
    let make = |p: &TerrainRecipe| TerrainGenerator::new(p.terrain.clone()).unwrap();
    let islands = make(builtin::recipe("islands"));
    let shallow = make(builtin::recipe("shallow_ocean"));
    let deep = make(builtin::recipe("deep_ocean"));
    let desert = make(builtin::recipe("desert"));
    let mut wet = 0;
    let mut high = f32::NEG_INFINITY;
    let mut low = f32::INFINITY;
    for x in -32..32 {
        for z in -32..32 {
            let p = DVec2::new(x as f64, z as f64) * 28.;
            wet += usize::from(islands.natural_height(p) < 0.);
            assert!(shallow.natural_height(p) < -5.);
            assert!(deep.natural_height(p) < -130.);
            let h = desert.natural_height(p);
            high = high.max(h);
            low = low.min(h);
        }
    }
    assert!((600..3500).contains(&wet), "wet samples {wet}");
    assert!(
        (25.0..70.0).contains(&(high - low)),
        "desert relief {}",
        high - low
    );
}
