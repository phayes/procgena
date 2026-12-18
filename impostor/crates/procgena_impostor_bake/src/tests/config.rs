//! Configurations, without a GPU.

use wgpu::Limits;

use crate::{BakeConfig, BakeError, Coverage, Normals};

const BASE: BakeConfig = BakeConfig {
    views_per_side: 8,
    texels_per_view: 256,
    smallest_view: 8,
    samples: 1,
    coverage: Coverage::Kept { cutoff: 0.5 },
    material: false,
    normals: Normals::Unit,
};

#[test]
fn levels_stop_at_the_smallest_view_or_an_odd_one() {
    let levels = |texels_per_view, smallest_view| {
        BakeConfig {
            texels_per_view,
            smallest_view,
            ..BASE
        }
        .levels()
    };
    assert_eq!(levels(256, 8), 6, "256 down to 8");
    assert_eq!(levels(192, 3), 7, "192 down to 3");
    assert_eq!(levels(64, 1), 7, "64 down to 1");
    assert_eq!(levels(12, 1), 3, "12, 6, 3");
    assert_eq!(levels(13, 1), 1);
    assert_eq!(levels(8, 8), 1);
}

#[test]
fn descriptors_fit_the_configuration() {
    let [colour, detail] = BASE.destination_descriptors();
    assert_eq!(colour.size.width, 2048);
    assert_eq!(colour.mip_level_count, 6);
    assert_eq!(colour.format, crate::COLOUR_FORMAT);
    assert_eq!(detail.format, crate::DETAIL_FORMAT);
    let [first, _] = BakeConfig { samples: 4, ..BASE }.first_level_descriptors();
    assert_eq!((first.sample_count, first.mip_level_count), (4, 1));
}

#[test]
fn the_material_is_half_size_with_one_level_fewer() {
    assert!(
        BASE.material_descriptors().is_none(),
        "none unless asked for"
    );
    let config = BakeConfig {
        samples: 4,
        material: true,
        ..BASE
    };
    let [first, material] = config.material_descriptors().unwrap();
    assert_eq!(config.material_levels(), 5, "views of 128 down to 8");
    assert_eq!(
        (first.size.width, first.sample_count, first.mip_level_count),
        (2048, 4, 1)
    );
    assert_eq!(
        (
            material.size.width,
            material.sample_count,
            material.mip_level_count
        ),
        (1024, 1, 5)
    );
    assert_eq!(material.format, crate::MATERIAL_FORMAT);
    // Each material level is as large as the colour level below it.
    for level in 0..config.material_levels() {
        assert_eq!(material.size.width >> level, config.level_size(level + 1));
    }
    // Views that can't be halved have none.
    let odd = BakeConfig {
        texels_per_view: 13,
        ..config
    };
    assert_eq!(odd.material_levels(), 0);
    assert!(odd.material_descriptors().is_none());
    assert!(matches!(
        odd.validate(&Limits::default()),
        Err(BakeError::Config(_))
    ));
}

#[test]
fn bad_configurations_are_errors() {
    let limits = Limits::default();
    assert_eq!(BASE.validate(&limits), Ok(()));
    let config_error =
        |config: BakeConfig| matches!(config.validate(&limits), Err(BakeError::Config(_)));
    assert!(config_error(BakeConfig {
        views_per_side: 0,
        ..BASE
    }));
    assert!(config_error(BakeConfig {
        texels_per_view: 0,
        ..BASE
    }));
    assert!(config_error(BakeConfig {
        smallest_view: 0,
        ..BASE
    }));
    assert!(config_error(BakeConfig { samples: 2, ..BASE }));
    for cutoff in [0.0, -0.5, 1.5, f32::NAN] {
        assert!(config_error(BakeConfig {
            coverage: Coverage::Kept { cutoff },
            ..BASE
        }));
    }
    assert!(config_error(BakeConfig {
        views_per_side: u32::MAX,
        ..BASE
    }));

    // 16384 texels along a side is over the default texture limit.
    let large = BakeConfig {
        views_per_side: 64,
        ..BASE
    };
    assert!(matches!(
        large.validate(&limits),
        Err(BakeError::OverLimit { .. })
    ));
}
