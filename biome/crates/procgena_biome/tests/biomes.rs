use glam::{DVec2, Vec2, Vec3Swizzles};
use procgena_biome::{BiomeFile, BiomeRecipe, Compute, PlacementArea, PlacementInput};
use procgena_core::recipe;
use procgena_terrain::{
    Boundary, Flags, Landform, Region, RegionId, STEEP_SLOPE, SampleDetail, Terrain,
};
use procgena_terrain_gpu::{AreaSample, Generator, PointBlocks};
use wgpu::BufferUsages;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

mod support;

fn square() -> Region {
    Region {
        id: RegionId(1),
        boundary: Boundary::Polygon(vec![
            DVec2::new(-128., -128.),
            DVec2::new(128., -128.),
            DVec2::new(128., 128.),
            DVec2::new(-128., 128.),
        ]),
        edges: vec![],
        corners: vec![],
    }
}

#[test]
fn covered_recipes_place_each_rule_and_respect_outer_masks() {
    for name in ["pine_glade", "rock_garden", "tg_coastal_glade"] {
        let p = BiomeRecipe::find(&support::library(), name).unwrap();
        let terrain = p.biome.build(p.default_seed, square(), &[]).unwrap();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(24.));
        let input = PlacementInput::new(&terrain, area, p.default_seed);
        let placed = p.biome.place(&terrain, input).unwrap();
        for rule in &p.biome.ecotope_rules {
            let count: usize = placed
                .layers()
                .iter()
                .filter(|l| l.prefix.ecotope == rule.key.salt())
                .map(|l| l.copies().len())
                .sum();
            assert!(count > 0, "{name} / {}", rule.key);
        }
        let empty = p.biome.place(&terrain, input.with_mask(&|_| 0.)).unwrap();
        assert!(empty.layers().iter().all(|l| l.copies().is_empty()));
    }
}

#[test]
fn a_biome_places_the_same_copies_whatever_the_request() {
    use std::collections::BTreeMap;
    // A slanted outline crosses the area, so region membership is tested too.
    let mut region = square();
    region.boundary = Boundary::Polygon(vec![
        DVec2::new(-128.3, -131.7),
        DVec2::new(37.1, -119.9),
        DVec2::new(12.7, 128.6),
        DVec2::new(-131.2, 117.4),
    ]);
    for name in ["pine_glade", "rock_garden"] {
        let p = BiomeRecipe::find(&support::library(), name).unwrap();
        let terrain = p.biome.build(p.default_seed, region.clone(), &[]).unwrap();
        // Rivers and roads are read from one place in the region.
        let anchor = |min: DVec2| terrain.field_plan(min, min + 8.).anchor;
        assert_eq!(anchor(DVec2::new(-20., 4.)), anchor(DVec2::new(31.5, -9.)));
        // Heights and slopes are compared as bits: a difference too small to
        // see can still tip a copy over a limit.
        let place = |min: DVec2, max: DVec2| {
            let area = PlacementArea::new((min + max) * 0.5, (max - min).as_vec2());
            let input = PlacementInput::new(&terrain, area, p.default_seed);
            let mut map = BTreeMap::new();
            for layer in p.biome.place(&terrain, input).unwrap().layers() {
                for c in layer.copies() {
                    let ground = [
                        c.transform.translation.y,
                        c.ground_gradient.x,
                        c.ground_gradient.y,
                    ];
                    let found = (
                        c.entry.clone(),
                        c.variant,
                        c.footprint,
                        ground.map(f32::to_bits),
                    );
                    assert!(map.insert(c.address, found).is_none());
                }
            }
            map
        };
        let whole = place(DVec2::new(-20., -24.), DVec2::new(44., 40.));
        assert!(whole.len() > 500, "{name}: {} copies", whole.len());
        // Uneven cuts give every piece its own size, centre and halo.
        let (xs, zs) = ([-20., -1.5, 17.25, 44.], [-24., 3.75, 40.]);
        let mut pieces = BTreeMap::new();
        for x in xs.windows(2) {
            for z in zs.windows(2) {
                pieces.extend(place(DVec2::new(x[0], z[0]), DVec2::new(x[1], z[1])));
            }
        }
        let missing = whole.keys().filter(|k| !pieces.contains_key(k)).count();
        let extra = pieces.keys().filter(|k| !whole.contains_key(k)).count();
        let changed = whole
            .iter()
            .filter(|(k, v)| pieces.get(k).is_some_and(|other| other != *v))
            .count();
        assert_eq!(
            (missing, extra, changed),
            (0, 0, 0),
            "{name}: missing, extra and changed copies of {}",
            whole.len()
        );
    }
}

#[test]
fn biome_documents_check_tags_and_weights() {
    let library = support::library();
    for bad in [
        "required: [bogus]",
        "landforms: [forest]",
        "weight: 1.1",
        "blend_metres: -2",
        "blend_metres: 1025",
        "excluded: [wet], required: [wet]",
        "ecotope: nonsense",
    ] {
        let rule = if bad.starts_with("ecotope") {
            bad.to_owned()
        } else {
            format!("ecotope: meadow, {bad}")
        };
        let text = format!("biome:\n  terrain: plains\n  ecotopes:\n    grass: {{{rule}}}\n");
        assert!(library.read::<BiomeFile>("test", &text).is_err(), "{bad}");
    }
    // The same Biome with a good rule reads, so each mistake above is what
    // was refused.
    let good = "biome:\n  terrain: plains\n  ecotopes:\n    grass: {ecotope: meadow}\n";
    assert!(library.read::<BiomeFile>("test", good).is_ok());
    let file = library.resolve::<BiomeFile>("pine_glade").unwrap();
    let saved = recipe::write(&*file, None);
    assert_eq!(
        library.read::<BiomeFile>("copy", &saved).unwrap().options,
        file.options
    );
}

#[test]
fn a_biome_naming_recipes_without_a_library_is_refused() {
    // The Terrain is given in full, so only the Ecotope names a recipe.
    let terrain = recipe::to_value(&support::terrain("plains").terrain);
    let text = recipe::to_yaml(&serde_json::json!({ "biome": {
        "terrain": terrain,
        "ecotopes": { "grass": { "ecotope": "meadow" } },
    }}));
    let ecotope = recipe::read::<BiomeFile>("bare", &text)
        .unwrap_err()
        .to_string();
    assert!(ecotope.contains("ecotopes.grass.ecotope"), "{ecotope}");
    assert!(ecotope.contains("ecotope recipe \"meadow\""), "{ecotope}");
    assert!(
        ecotope.contains("Library::read or Library::resolve"),
        "{ecotope}"
    );
    let terrain = recipe::read::<BiomeFile>("bare", "biome:\n  terrain: plains\n")
        .unwrap_err()
        .to_string();
    assert!(terrain.contains("biome.terrain"), "{terrain}");
    assert!(terrain.contains("terrain recipe \"plains\""), "{terrain}");
}

#[test]
fn a_biome_file_must_name_its_terrain() {
    let library = support::library();
    let missing = library
        .read::<BiomeFile>("bare", "biome:\n  default_seed: 3\n")
        .unwrap_err()
        .to_string();
    assert!(missing.contains("`terrain: plains`"), "{missing}");
    let missing = recipe::read::<BiomeFile>("bare", "biome:\n  default_seed: 3\n")
        .unwrap_err()
        .to_string();
    assert!(missing.contains("must name its terrain"), "{missing}");
}

#[test]
fn a_biome_on_a_base_reads_only_through_a_library() {
    let text = "base: pine_glade\nbiome:\n  default_seed: 9\n";
    let error = recipe::read::<BiomeFile>("mine", text).unwrap_err();
    assert!(
        matches!(
            error,
            procgena_core::recipe::RecipeFileError::BaseNeedsLibrary { .. }
        ),
        "{error}"
    );
    let read = support::library().read::<BiomeFile>("mine", text).unwrap();
    assert_eq!(read.options.default_seed, 9);
    assert!(read.options.terrain.is_some());
}

#[test]
fn a_biome_on_the_default_terrain_still_writes_it() {
    use procgena_biome::{BiomeOptions, BiomeTerrain};
    use procgena_core::recipe::RecipeMeta;
    let file = BiomeFile {
        meta: RecipeMeta {
            key: "flat".into(),
            name: "Flat".into(),
            ..RecipeMeta::default()
        },
        options: BiomeOptions {
            terrain: Some(BiomeTerrain::new(
                procgena_terrain::TerrainOptions::default(),
            )),
            ..BiomeOptions::default()
        },
    };
    let saved = recipe::write(&file, None);
    assert!(saved.contains("terrain:"), "{saved}");
    let read = support::library()
        .read::<BiomeFile>("flat", &saved)
        .unwrap();
    assert_eq!(read.options, file.options);
}

/// The landform the GPU finds at each of `points`, which are in metres.
///
/// `width` is the width in metres of the World blocks to work the ground out
/// in. With the width that placement used, the ground has the same bits.
fn landforms_on_the_gpu(terrain: &Terrain, points: &[Vec2], width: f64) -> Vec<Landform> {
    let gpu = Compute::headless().unwrap();
    let generator = Generator::new(gpu.device()).unwrap();
    let positions: Vec<_> = points.iter().map(|p| [p.x, p.y, 1., 1.]).collect();
    let positions = gpu.device().create_buffer_init(&BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&positions),
        usage: BufferUsages::STORAGE,
    });
    let blocks = PointBlocks {
        origin: DVec2::ZERO,
        reach: 128.,
        width,
    };

    let mut encoder = gpu.device().create_command_encoder(&Default::default());
    let count = points.len() as u32;
    let area = generator
        .sample_points(&mut encoder, terrain, blocks, &positions, count)
        .unwrap();
    let read = gpu.read(encoder, &[area.samples()]).unwrap();
    let samples: Vec<AreaSample> = bytemuck::pod_collect_to_vec(&read[0]);
    let landform = |s: &AreaSample| Landform::ALL[s.landform as usize];
    samples.iter().map(landform).collect()
}

#[test]
fn hard_filters_use_the_actual_ground_at_each_instance() {
    let mut biome = BiomeRecipe::find(&support::library(), "pine_glade")
        .unwrap()
        .biome;
    let terrain = biome.build(4, square(), &[]).unwrap();
    biome.ecotope_rules.retain(|r| r.key.as_str() == "glade");
    let rule = &mut biome.ecotope_rules[0];
    rule.landforms = vec![Landform::Plain, Landform::Valley, Landform::Basin];
    rule.blend_metres = 0.;
    let allowed = rule.landforms.clone();

    // On the second square, some ground is so close to the steepest that a
    // plain can be that rounding alone decides its landform.
    let centres = [DVec2::ZERO, DVec2::new(30., -60.)];
    let input =
        |centre| PlacementInput::new(&terrain, PlacementArea::new(centre, Vec2::splat(24.)), 4);
    for centre in centres {
        let placement = biome.place(&terrain, input(centre)).unwrap();
        let layer = &placement.layers()[0];
        assert!(!layer.copies().is_empty());

        // Placement works in blocks 32 cells wide.
        assert_eq!(layer.settings.cell, 0.125);
        let points: Vec<_> = layer
            .copies()
            .iter()
            .map(|copy| copy.transform.translation.xz() + centre.as_vec2())
            .collect();
        let landforms = landforms_on_the_gpu(&terrain, &points, 32. * 0.125);
        for (landform, point) in landforms.iter().zip(&points) {
            assert!(allowed.contains(landform), "{landform:?} at {point}");
        }

        // The terrain's own code on the CPU agrees at every copy, except
        // that the two slopes can differ by up to 0.00055. A copy that close
        // to the steepest that a plain can be may be on a slope there.
        let on_the_cpu = |point: Vec2| {
            let sample = terrain.query(point.as_dvec2(), SampleDetail::Labels);
            let over = sample.measures.unwrap().slope - STEEP_SLOPE;
            (sample.labels.unwrap().landform, over)
        };
        let mut rounded = 0;
        for &point in &points {
            let (landform, over) = on_the_cpu(point);
            if !allowed.contains(&landform) {
                let rounding = landform == Landform::Slope && over < 0.0006;
                assert!(rounding, "{landform:?} at {point}, {over} too steep");
                rounded += 1;
            }
        }
        assert!(rounded <= 3, "{rounded} of {}", points.len());

        // There is ground here that nothing may grow on.
        let squares = (0..24 * 24).map(|i| Vec2::new((i % 24) as f32, (i / 24) as f32));
        let mut ground = squares.map(|corner| on_the_cpu(centre.as_vec2() + corner - 11.5));
        assert!(ground.any(|(landform, over)| landform == Landform::Slope && over > 0.01));
    }

    biome.ecotope_rules[0].required = Flags::ROAD_BANK;
    for centre in centres {
        let filtered = biome.place(&terrain, input(centre)).unwrap();
        assert!(filtered.layers()[0].copies().is_empty());
    }
}

#[test]
fn regional_map_applies_flags_and_weights_across_a_transition() {
    use procgena_terrain::{Flags, Labels, Landform};
    let biome = &BiomeRecipe::find(&support::library(), "pine_glade")
        .unwrap()
        .biome;
    let labels = (0..16)
        .map(|x| Labels {
            landform: if x < 8 {
                Landform::Plain
            } else {
                Landform::Ridge
            },
            flags: if x == 14 { Flags::ROAD } else { Flags::NONE },
        })
        .collect::<Vec<_>>();
    let map = biome.coverage_grid(&labels, 16, 1.).unwrap();
    for (rule, row) in biome.ecotope_rules.iter().zip(map) {
        assert_eq!(row[14], 0.);
        if rule.key.as_str() == "glade" {
            assert_eq!(row[0], 1.);
            assert!(row[7] > 0.5 && row[8] > 0. && row[8] < 0.5);
            assert_eq!(row[15], 0.);
        } else {
            assert_eq!(row[0], 0.);
            assert!(row[7] > 0. && row[8] > row[7]);
            assert_eq!(row[15], 0.65);
        }
    }
}

#[test]
fn region_preview_preserves_placements_when_adding_detail() {
    use procgena_core::FlatGround;
    let recipe = BiomeRecipe::find(&support::library(), "pine_glade").unwrap();
    let biome = &recipe.biome;
    let glade = biome
        .ecotope_rules
        .iter()
        .position(|rule| rule.key.to_string() == "glade")
        .unwrap();
    let area = PlacementArea::new(DVec2::new(-12., 5.), Vec2::splat(24.));
    let input = PlacementInput::new(&FlatGround, area, 4);
    let draw = |budget| {
        biome
            .preview_coverage(RegionId(7), input, budget, |index, _| {
                f32::from(index == glade)
            })
            .unwrap()
    };
    let coarse = draw(1024);
    let fine = draw(500000);
    let mut count = 0;
    for layer in coarse.layers() {
        for copy in layer.copies() {
            assert_eq!(layer.prefix.ecotope, biome.ecotope_rules[glade].key.salt());
            assert!(fine.layers().iter().any(|l| l.copies().contains(copy)));
            count += 1;
        }
    }
    // Meadow grass has 12 crowns per placed clump. A 24 m square at
    // 60 crowns/m² should contain about 2,880 clumps at full density.
    // The coarse preview visits one candidate per 16 × 16 block.
    let full: usize = fine.layers().iter().map(|l| l.copies().len()).sum();
    assert!((2..=32).contains(&count), "{count} coarse meadow clumps");
    assert!((2_592..=3_168).contains(&full), "{full} meadow clumps");
}
