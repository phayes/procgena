//! Checks GPU crown generation against the CPU model, including mesh-class routing and
//! whole-plant overflow handling. A crown is the set of stems sharing one root.

use super::*;
use crate::shader_model::ShapeClass;
use crate::{CoverBuffer, PlantBranches, PlantParams};

/// Five stems per crown exercise multi-stem expansion and whole-crown accounting.
const STEMS: u32 = 5;

/// A sparse fern field with `STEMS` fronds per plant and 12 leaflets per frond.
fn fern_field() -> PlantCover {
    let fern = PlantParams {
        height: Vec2::new(0.5, 0.9),
        width: 0.01,
        lean: 0.4,
        stems_per_plant: STEMS,
        levels: [
            PlantBranches {
                count: 12,
                length: 0.3,
                width: 0.3,
                ..PlantBranches::NONE
            },
            PlantBranches::NONE,
        ],
        ..PlantParams::MEADOW_GRASS
    };
    PlantCover::with_options(
        Vec2::ZERO,
        CoverBuffer::default()
            .with_plants(vec![CoverEntry::new(fern)])
            .with_density(3.0),
    )
}

/// Counts non-zero-height stems by their packed root coordinates. The key keeps word 0
/// and only the root-height bits of word 1, excluding direction and seed.
fn stems_by_root(words: &[[u32; 4]]) -> HashMap<(u32, u32), u32> {
    let mut crowns = HashMap::new();
    for w in words.iter().filter(|w| w[2] & 0xff != 0) {
        *crowns.entry((w[0], w[1] & 0xffff)).or_insert(0) += 1;
    }
    crowns
}

#[test]
#[ignore = "needs a GPU: cargo test -- --ignored gpu"]
fn gpu_ferns_grow_in_their_own_class_as_whole_crowns_as_the_mirror_places_them() {
    let mut app = app_with_field(fern_field());
    wait_for_plants(&mut app);
    let tables = app.world().resource::<FieldTables>().clone();
    assert_eq!(
        *tables.shape_classes,
        vec![ShapeClass { children: [12, 0] }],
        "one branched class, for 12 leaflets"
    );

    // Fern instances must occupy only the first branched class, leaving blade buckets
    // empty.
    let table = bucket_table(&mut app);
    let counts = &table[..MAX_BUCKETS];
    assert_eq!(counts[..3], [0, 0, 0], "{counts:?}");
    assert!(counts[3..6].iter().sum::<u32>() > 0, "{counts:?}");
    assert_eq!(counts[6..MAX_BUCKETS].iter().sum::<u32>(), 0, "{counts:?}");

    // Every visible root must retain its complete set of stems.
    let (_, words) = gpu_words(&mut app).expect("a grass view");
    let crowns = stems_by_root(&words);
    assert!(crowns.len() > 50, "{} crowns", crowns.len());
    assert!(
        crowns.values().all(|&stems| stems == STEMS),
        "every crown has its {STEMS} stems"
    );

    // Check placement and packed dimensions against the CPU prediction.
    generation_matches_the_cpu_mirror_in(app, crate::PlantSettings::HIGH);
}

#[test]
#[ignore = "needs a GPU: cargo test -- --ignored gpu"]
fn gpu_crowns_that_do_not_fit_are_dropped_whole() {
    // Limit storage to 304 stems, forcing this dense scene to drop plants.
    let mut app = app_with_field(fern_field());
    app.insert_resource(crate::PlantSettings {
        plant_capacity: 304,
        ..crate::PlantSettings::HIGH
    });
    wait_for_plants(&mut app);
    for _ in 0..3 {
        app.update();
    }
    let table = bucket_table(&mut app);
    let overflowing: Vec<(u32, u32)> = (3..6)
        .map(|b| (table[b], table[CAPACITY_AT + b]))
        .filter(|&(count, capacity)| count > capacity)
        .collect();
    // Ensure a bucket runs out of space partway through a crown's set of stems.
    // That crown must be dropped whole rather than drawn with missing stems.
    assert!(
        overflowing
            .iter()
            .any(|&(_, capacity)| capacity % STEMS != 0),
        "the scene should overflow a bucket mid-crown: {overflowing:?}"
    );
    let (_, words) = gpu_words(&mut app).expect("a grass view");
    let crowns = stems_by_root(&words);
    assert!(!crowns.is_empty());
    assert!(
        crowns.values().all(|&stems| stems == STEMS),
        "no crown is drawn in part: {crowns:?}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn gpu_explicit_bracken_roots_replace_scatter_and_keep_their_height() {
    use crate::{PlacedCrown, PlacedCrowns};
    let mut app = app_with_field(PlantCover::new(
        Vec2::ONE,
        vec![CoverEntry::new(crate::tests::plant("mature_bracken"))],
    ));
    let world = app.world_mut();
    let entity = world
        .query_filtered::<Entity, With<PlantCover>>()
        .single(world)
        .unwrap();
    world.entity_mut(entity).insert(PlacedCrowns(
        [
            PlacedCrown {
                root: Vec3::new(1., 0.75, 9.),
                seed: 42,
                facing: 0.25,
                scale: 1.,
            },
            PlacedCrown {
                root: Vec3::new(-4., 0.25, 12.),
                seed: 99,
                facing: 0.5,
                scale: 0.5,
            },
        ]
        .into(),
    ));
    wait_for_plants(&mut app);
    let (view, words) = gpu_words(&mut app).unwrap();
    let crowns = stems_by_root(&words);
    assert_eq!(crowns.len(), 2);
    let origin = view.instance_origin;
    let decode = |n: u32, span: f32| ((n & 0xffff) as f32 / 65535. - 0.5) * 2. * span;
    // The harness translates the field by (3, 0.5, -4).
    for expected in [Vec3::new(4., 1.25, 5.), Vec3::new(-1., 0.75, 8.)] {
        assert!(
            crowns.iter().any(|(&(xz, y), &count)| {
                let at = origin.truncate()
                    + Vec3::new(
                        decode(xz, origin.w),
                        decode(y, view.limits.w),
                        decode(xz >> 16, origin.w),
                    );
                count == 3 && at.distance(expected) < 0.02
            }),
            "{expected:?} {crowns:?}"
        );
    }
}
