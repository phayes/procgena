//! Checks that copies in a GPU buffer are sorted into chunks as the CPU sorts
//! listed ones.

use std::collections::BTreeMap;

use bevy::math::{Mat3, Quat};
use procgena_core_bevy::instanced::PlacedBuffer;

use super::*;
use crate::{ClumpCopies, ClumpGroup, PlacedClump, PlacedClumpBuffer, PlacedClumps};

/// The largest scale of a copy, and how far copies stand past the field.
const LARGEST: f32 = 1.4;
const OVERHANG: f32 = 3.0;
/// The copies of each variant, with its seed.
const GROUPS: [(u32, u32); 3] = [(6000, 11), (1, 12), (3500, 13)];

/// A copy as placement writes it, and as the CPU lists it.
struct Copy {
    words: [u32; 20],
    listed: PlacedClump,
}

/// Copies spread over a field of `size` and beyond it, on uneven ground.
fn scattered(size: Vec2) -> Vec<Copy> {
    let mut rng = 1u32;
    let mut unit = || {
        rng = shader_model::hash(rng.wrapping_add(0x9e37_79b9));
        (rng >> 8) as f32 / 16_777_216.0
    };
    let seeds = GROUPS
        .iter()
        .flat_map(|&(count, seed)| (0..count).map(move |_| seed));
    seeds
        .map(|seed| {
            let reach = size + 2.0 * OVERHANG;
            let at = (Vec2::new(unit(), unit()) - 0.5) * reach;
            let root = Vec3::new(at.x, 6.0 * unit() - 4.0, at.y);
            let gradient = Vec2::new(unit(), unit()) - 0.5;
            let scale = LARGEST * (0.4 + 0.6 * unit());
            let turn = Quat::from_rotation_y(6.0 * unit());
            let axes = Mat3::from_quat(turn) * scale;
            let along = |axis: Vec3| Vec3::new(axis.x, gradient.dot(axis.xz()), axis.z);

            let mut words = [0; 20];
            for (i, axis) in [axes.x_axis, axes.y_axis, axes.z_axis].iter().enumerate() {
                let row = [axis.x, axis.y, axis.z, root[i]];
                words[4 * i..4 * i + 4].copy_from_slice(&row.map(f32::to_bits));
            }
            words[16..18].copy_from_slice(&gradient.to_array().map(f32::to_bits));
            Copy {
                words,
                listed: PlacedClump {
                    root,
                    x_axis: along(axes.x_axis),
                    z_axis: along(axes.z_axis),
                    seed,
                    scale: axes.z_axis.length() / LARGEST,
                },
            }
        })
        .collect()
}

fn clumps(copies: ClumpCopies) -> PlacedClumps {
    PlacedClumps {
        copies,
        crowns: 3,
        radius: 0.4,
        tufts: 0.3,
        tuft_size: 0.5,
    }
}

/// `copies` in a buffer on the app's own GPU device.
fn placed(app: &App, copies: &[Copy]) -> ClumpCopies {
    let device = app.sub_app(RenderApp).world().resource::<RenderDevice>();
    let words: Vec<u32> = copies.iter().flat_map(|copy| copy.words).collect();
    let buffer =
        device.create_buffer_with_data(&bevy::render::render_resource::BufferInitDescriptor {
            label: Some("placed copies"),
            contents: bytemuck::cast_slice(&words),
            usage: BufferUsages::STORAGE,
        });
    let compute = app.world().resource::<procgena_core_bevy::RenderCompute>();
    let mut end = 0;
    let groups = GROUPS.map(|(count, seed)| {
        end += count;
        ClumpGroup {
            copies: end - count..end,
            seed,
        }
    });
    ClumpCopies::Placed(PlacedClumpBuffer {
        source: PlacedBuffer {
            compute: (**compute).clone(),
            buffer: (*buffer).clone(),
        },
        groups: groups.into(),
        largest: LARGEST,
        overhang: OVERHANG,
    })
}

/// What `generate` reads of a chunk of clumps.
#[derive(Debug)]
struct Sorted {
    count: u32,
    /// Crowns, radius, tufts, tuft size, margin, lowest and highest ground.
    header: Vec<f32>,
    copies: Vec<[u32; 12]>,
}

/// Every chunk with copies, by its World coordinates.
fn sorted(app: &mut App) -> BTreeMap<[i32; 2], Sorted> {
    let tables = app.world().resource::<FieldTables>().clone();
    let offset = tables.masks.len() + tables.heights.len();
    let world = app.sub_app_mut(RenderApp).world_mut();
    let (device, queue) = (
        world.resource::<RenderDevice>().clone(),
        world.resource::<RenderQueue>().clone(),
    );
    let scene = world.resource::<PlantShared>().scene.clone();
    let words = read_buffer(&device, &queue, &scene, scene.size());

    let mut chunks = BTreeMap::new();
    for chunk in tables.chunks.iter() {
        let start = chunk.ids.w as usize + offset;
        let count = words[start - 1];
        if count == 0 {
            continue;
        }
        assert_ne!(count & 0x8000_0000, 0);
        let crowns = count & 0x7fff_ffff;
        let first = start + words[start + 7] as usize;
        let (copies, _) = words[first..].as_chunks::<12>();
        let sorted = Sorted {
            count: crowns,
            header: words[start..start + 7]
                .iter()
                .map(|&w| f32::from_bits(w))
                .collect(),
            copies: copies[..crowns as usize / 3].to_vec(),
        };
        let old = chunks.insert([chunk.ids.y as i32, chunk.ids.z as i32], sorted);
        assert!(old.is_none(), "each chunk is there once");
    }
    chunks
}

/// Checks that both hold the same copies in the same chunks, up to rounding.
fn assert_same(gpu: &BTreeMap<[i32; 2], Sorted>, cpu: &BTreeMap<[i32; 2], Sorted>) {
    assert!(gpu.keys().eq(cpu.keys()));
    let near = |a: f32, b: f32| (a - b).abs() < 2e-4;
    for (at, cpu) in cpu {
        let gpu = &gpu[at];
        assert_eq!(gpu.count, cpu.count, "{at:?}");
        let pairs = gpu.header.iter().zip(&cpu.header);
        assert!(
            pairs.clone().all(|(&a, &b)| near(a, b)),
            "{at:?}: {pairs:?}"
        );
        let mut left = gpu.copies.clone();
        for copy in &cpu.copies {
            let same = |other: &[u32; 12]| {
                other.iter().zip(copy).enumerate().all(|(i, (&a, &b))| {
                    let (x, y) = (f32::from_bits(a), f32::from_bits(b));
                    match i {
                        3 => a == b,
                        // Turns, which may differ by whole ones.
                        4 => near((x - y + 0.5).rem_euclid(1.0), 0.5),
                        _ => near(x, y),
                    }
                })
            };
            let found = left.iter().position(same);
            left.swap_remove(found.unwrap_or_else(|| panic!("{at:?}: {copy:?} is missing")));
        }
        assert!(left.is_empty());
    }
}

/// The lowest and highest ground of every chunk where the CPU knows it.
fn ground(app: &App) -> BTreeMap<[i32; 2], [f32; 2]> {
    let tables = app.world().resource::<FieldTables>();
    let known = tables.chunks.iter().filter_map(|chunk| {
        let at = [chunk.ids.y as i32, chunk.ids.z as i32];
        chunk.ground().map(|ground| (at, ground))
    });
    known.collect()
}

/// Checks that the CPU learns the ground of every chunk with copies, and of no
/// other.
fn assert_ground(app: &mut App, cpu: &BTreeMap<[i32; 2], Sorted>) {
    // It arrives some frames after the copies are drawn.
    for _ in 0..600 {
        if ground(app).len() >= cpu.len() {
            break;
        }
        app.update();
    }
    let known = ground(app);
    assert_eq!(
        known.keys().collect::<Vec<_>>(),
        cpu.keys().collect::<Vec<_>>(),
        "chunks with known ground"
    );
    for (at, ground) in &known {
        let expected = Vec2::from_slice(&cpu[at].header[5..]);
        assert!(Vec2::from(*ground).abs_diff_eq(expected, 2e-4), "{at:?}");
    }
}

/// Gives a field these clumps, and updates until they are drawn.
fn draw(app: &mut App, entity: Entity, copies: ClumpCopies) {
    app.world_mut().entity_mut(entity).insert(clumps(copies));
    for _ in 0..5 {
        app.update();
    }
    wait_for_plants(app);
}

#[test]
#[ignore = "needs a GPU"]
fn gpu_copies_in_a_buffer_are_sorted_as_listed_ones() {
    // Turned, stretched and across the World's origin.
    let transform = Transform::from_xyz(-7.0, 0.5, 3.0)
        .with_rotation(Quat::from_rotation_y(0.7))
        .with_scale(Vec3::new(1.5, 1.0, 0.8));
    let mut app = headless_app_with(transform, PlantGround::Flat);
    set_harness_field(
        &mut app,
        PlantCover::new(
            Vec2::ONE,
            vec![CoverEntry::new(crate::tests::plant("mature_bracken"))],
        ),
    );
    app.update();
    let world = app.world_mut();
    let mut fields = world.query::<(Entity, &PlantCover)>();
    let (entity, size) = fields.single(world).map(|(e, f)| (e, f.size)).unwrap();
    let copies = scattered(size);
    let listed = || ClumpCopies::Listed(copies.iter().map(|copy| copy.listed).collect());

    draw(&mut app, entity, listed());
    let cpu = sorted(&mut app);
    assert!(cpu.len() > 8, "{} chunks", cpu.len());
    assert!(
        cpu.values().any(|chunk| chunk.count > 512),
        "several slices"
    );
    let source = placed(&app, &copies);
    draw(&mut app, entity, source.clone());
    assert_same(&sorted(&mut app), &cpu);

    assert_ground(&mut app, &cpu);

    // It keeps the ground when another field comes that draws the same buffer.
    // That field's mask moves everything after it in the scene.
    let mask = Image::new_fill(
        bevy::render::render_resource::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        &[255, 255, 0, 255],
        TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::default(),
    );
    let mask = app.world_mut().resource_mut::<Assets<Image>>().add(mask);
    let mut cover = PlantCover::new(
        size,
        vec![CoverEntry::new(crate::tests::plant("mature_bracken"))],
    );
    cover.density_map = Some(mask);
    let at = Transform::from_xyz(200.0, 0.0, 0.0);
    let other = app
        .world_mut()
        .spawn((cover, at, clumps(source.clone())))
        .id();
    app.update();
    let known = ground(&app);
    assert!(cpu.keys().all(|at| known.contains_key(at)));

    // Both are sorted into their own part of the scene.
    draw(&mut app, other, source.clone());
    assert!(!app.world().resource::<FieldTables>().masks.is_empty());
    let both = sorted(&mut app);
    draw(&mut app, entity, listed());
    draw(&mut app, other, listed());
    let listed_both = sorted(&mut app);
    assert!(listed_both.len() > cpu.len() + 8);
    assert_same(&both, &listed_both);
    draw(&mut app, entity, source.clone());
    draw(&mut app, other, source.clone());
    assert_ground(&mut app, &listed_both);

    // They are sorted again when the other field goes.
    app.world_mut().despawn(other);
    app.update();
    app.update();
    assert_same(&sorted(&mut app), &cpu);
    assert_ground(&mut app, &cpu);

    // A moved field sorts its copies into other chunks.
    let moved = transform
        .with_translation(Vec3::new(20.0, -2.0, -31.0))
        .with_rotation(Quat::from_rotation_y(-2.0));
    app.world_mut().entity_mut(entity).insert(moved);
    draw(&mut app, entity, listed());
    let cpu = sorted(&mut app);
    draw(&mut app, entity, source);
    assert_same(&sorted(&mut app), &cpu);
    assert_ground(&mut app, &cpu);
}
