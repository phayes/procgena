use super::*;
use crate::cover::CoverBuffer;
use crate::presets::PlantPreset;
fn assert_unit_segment(segment: &PlantSegment, name: &str, main_stem: bool) {
    for unit in [segment.profile, segment.stiffness, segment.fold] {
        assert!((0.0..=1.0).contains(&unit), "{name}");
    }
    let most_droop = if main_stem { 2.0 } else { 1.0 };
    assert!((0.0..=most_droop).contains(&segment.droop), "{name}");
}

/// Checks that every setting of `plant` is in its valid range.
fn assert_valid_plant(plant: &PlantParams, name: &str) {
    assert!(
        plant.height.x >= 0.0 && plant.height.x <= plant.height.y,
        "{name}"
    );
    assert!(plant.width > 0.0, "{name}");
    for unit in [
        plant.lean,
        plant.translucency,
        plant.specular,
        plant.root_occlusion,
        plant.tufts,
    ] {
        assert!((0.0..=1.0).contains(&unit), "{name}");
    }
    assert!(plant.tuft_size > 0.0, "{name}");
    assert!((0.0..0.9).contains(&plant.head_length), "{name}");
    assert!(
        (1..=MAX_STEMS_PER_PLANT).contains(&plant.stems_per_plant),
        "{name}"
    );
    assert_unit_segment(&plant.segment, name, true);
    let [first, second] = &plant.levels;
    assert!(first.is_on() || !second.is_on(), "{name}: levels in order");
    for level in &plant.levels {
        assert!(level.count <= MAX_BRANCHES, "{name}");
        assert_unit_segment(&level.segment, name, false);
    }
}

#[test]
fn every_preset_is_valid_and_looks_like_no_other() {
    let plants: Vec<_> = PlantPreset::all().collect();
    for preset in &plants {
        assert_valid_plant(&preset.plant, &preset.key);
    }
    for (index, preset) in plants.iter().enumerate() {
        for other in &plants[index + 1..] {
            assert_ne!(
                preset.plant, other.plant,
                "{} and {}",
                preset.key, other.key
            );
        }
    }
}

#[test]
fn a_field_grows_each_plant_at_its_density_times_both_scales() {
    let sparse = PlantParams {
        density: 2.0,
        ..PlantParams::FERN
    };
    let dense = PlantParams {
        density: 80.0,
        ..PlantParams::MOSS
    };
    let field = CoverBuffer::default().with_plants(vec![
        CoverEntry::new(sparse).scaled(0.5),
        CoverEntry::new(dense),
    ]);
    assert_eq!(field.plants[0].density(), 1.0);
    assert_eq!(field.density(), 81.0);
    let half = CoverBuffer {
        density_scale: 0.5,
        ..field.clone()
    };
    assert_eq!(half.density(), 40.5);

    // with_density changes the field's scale and keeps the mix.
    let thin = field.clone().with_density(27.0);
    assert!((thin.density() - 27.0).abs() < 1e-4);
    assert_eq!(thin.plants, field.plants);

    // Negative scales count as nothing, and a field with nothing growing
    // keeps its scale.
    assert_eq!(CoverEntry::new(sparse).scaled(-1.0).density(), 0.0);
    let bare = CoverBuffer::default().with_plants(vec![CoverEntry::new(sparse).scaled(0.0)]);
    assert_eq!(bare.clone().with_density(10.0), bare);
}
