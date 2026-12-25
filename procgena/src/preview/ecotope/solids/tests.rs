use super::*;
use crate::preview::biome::{Region, Window, built_in};
use futures_lite::future::block_on;
use glam::{IVec2, Mat4, Quat, Vec3};
use std::sync::atomic::AtomicBool;

fn gpu() -> (Device, Queue) {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    block_on(adapter.request_device(&Default::default())).unwrap()
}

/// Reads whole buffers back after running the commands in `encoder`.
fn read<T: bytemuck::Pod>(
    (d, q): (&Device, &Queue),
    mut encoder: CommandEncoder,
    buffers: &[&Buffer],
) -> Vec<Vec<T>> {
    let staging = buffers.iter().map(|buffer| {
        let staging = d.create_buffer(&BufferDescriptor {
            label: None,
            size: buffer.size(),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
        staging
    });
    let staging: Vec<_> = staging.collect();
    q.submit([encoder.finish()]);
    for buffer in &staging {
        buffer.map_async(MapMode::Read, .., |r| r.unwrap());
    }
    d.poll(PollType::wait_indefinitely()).unwrap();
    let copy = |b: &Buffer| bytemuck::pod_collect_to_vec(&b.get_mapped_range(..).unwrap());
    staging.iter().map(copy).collect()
}

#[test]
#[ignore = "requires a GPU"]
fn copies_are_seated_where_the_survey_has_its_ground() {
    let (d, q) = gpu();
    let kernels = Arc::new(Kernels::new(&d));
    for name in ["pine_glade", "rock_garden"] {
        let biomes = built_in(name);
        let region = Region::new(&biomes).unwrap();
        let tiles = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
        for window in [
            Window::default(),
            Window::at(3, IVec2::new(5, -9)),
            Window::at(3, IVec2::new(6, -9)),
            Window::at(5, IVec2::new(-37, 22)),
        ] {
            let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
            let (_, seating) = tiles.instances(&biomes, &survey).unwrap();
            let expected = tiles.seated(&seating, &survey);
            assert_eq!(expected.len(), seating.rows as usize);

            // Seat the copies twice, as a repeat must give the same bits.
            let mut runs = Vec::new();
            for _ in 0..2 {
                let mut e = d.create_command_encoder(&Default::default());
                let solids =
                    Solids::new(&d, &mut e, kernels.clone(), &tiles, &seating, &survey).unwrap();
                runs.push(read::<[f32; 16]>((&d, &q), e, &[&solids.seated]).remove(0));
            }
            assert!(runs[0] == runs[1], "{name} {window:?}");

            // Everything but the height is exact.
            let (mut inside, mut worst) = (0, 0f32);
            for (got, want) in runs[0].iter().zip(&expected) {
                let flat = |m: &[f32; 16]| {
                    let mut m = m.map(f32::to_bits);
                    m[13] = 0;
                    m
                };
                assert_eq!(flat(got), flat(want), "{name} {window:?}");
                if want[15] != 0. {
                    inside += 1;
                    worst = worst.max((got[13] - want[13]).abs());
                }
            }
            eprintln!("{name} {window:?}: {inside} copies, heights within {worst} m");
            assert!(inside > 0, "{name} {window:?}");
            assert!(worst < 0.0001, "{name} {window:?}: {worst} m");
        }
    }
}

/// A mesh of `vertices` vertices that is only counted, never drawn.
fn mesh(d: &Device, vertices: u32, grown: bool) -> GpuMesh {
    let buffer = |usage, words: &[u32]| {
        d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            usage,
            contents: bytemuck::cast_slice(words),
        })
    };
    let args = || {
        let usage = BufferUsages::INDIRECT | BufferUsages::COPY_SRC;
        buffer(usage, &[vertices, 1, 0, 0])
    };
    GpuMesh {
        vertices: buffer(BufferUsages::VERTEX, &[0; 4]),
        // A grown mesh has a capacity here and its own count in its draw.
        vertex_count: if grown { vertices + 999 } else { vertices },
        indirect: grown.then(args),
        bounds: buffer(BufferUsages::STORAGE, &[0; 8]),
        materials: Default::default(),
        sprigs: None,
    }
}

#[test]
#[ignore = "requires a GPU"]
fn each_copy_gets_the_levels_the_host_would_pick() {
    use super::super::lod::{Route, Split};
    let (d, q) = gpu();

    // Copies whose size runs through every change of level, some of them
    // beyond the edge of the view or outside the window.
    let count = 1000u32;
    let copies: Vec<[f32; 16]> = (0..count)
        .map(|i| {
            let size = 0.2 + 2.8 * (i % 400) as f32 / 400.;
            let turn = Quat::from_rotation_y(i as f32);
            let at = Vec3::new(i as f32 % 37. - 18., i as f32 % 5., i as f32 % 23. - 11.);
            let mut m = Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, at);
            m.w_axis.w = f32::from(u8::from(i % 7 != 0));
            m.to_cols_array()
        })
        .collect();
    let seated = d.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        contents: bytemuck::cast_slice(&copies),
    });
    let solids = Solids {
        kernels: Arc::new(Kernels::new(&d)),
        seated,
        levels: OnceLock::new(),
    };

    let view = crate::preview::View {
        yaw: 0.7,
        pitch: 0.9,
        ..Default::default()
    };
    let [right, up, back] = view.axes();
    let edge = [9., 7.];
    let (full, lower) = (mesh(&d, 300, true), mesh(&d, 90, false));
    let (pixels, diagonal) = (100., 0.5);

    // Two choices share the buffers, each with rows of its own.
    let routes = [(0..400, Route::Direct), (400..count, Route::Reduced)];
    let choices = routes.clone().map(|(rows, route)| Choice {
        rows,
        pixels,
        diagonal,
        start: route.start(),
        mesh: &full,
        lower: (route == Route::Reduced).then_some(&lower),
    });

    // Choose for more views too, which must replace all of the first. The last is
    // in perspective, from among the copies.
    let mut faded = 0;
    let distance = 14.;
    let among = 14. * back;
    let views = [
        ([1.5, -2.5], None),
        ([-9.5, 6.], None),
        ([0., 0.], Some(among)),
    ];
    for (view, (pan, eye)) in views.into_iter().enumerate() {
        let sight = Sight {
            eye: eye.map_or([0.; 4], |at: Vec3| at.extend(distance).to_array()),
            right: right.extend(pan[0]).to_array(),
            up: up.extend(pan[1]).to_array(),
            edge,
        };
        let mut e = d.create_command_encoder(&Default::default());
        let chosen = solids.choose(&d, &mut e, sight, &choices);
        q.submit([e.finish()]);

        // Each draw has the vertices of its own mesh.
        let vertices = |t: &Transforms| t.live_draw(&d, &q).unwrap()[0];
        assert_eq!(vertices(&chosen[0].full), 300);
        assert_eq!(vertices(chosen[1].lower.as_ref().unwrap()), 90);
        assert_eq!(vertices(&chosen[1].full), 300);

        for ((rows, route), chosen) in routes.iter().zip(chosen) {
            // Pick the levels on the host.
            let mut want = Split::default();
            for m in &copies[rows.start as usize..rows.end as usize] {
                let root = Vec3::from_slice(&m[12..]) - eye.unwrap_or(Vec3::ZERO);
                let scale = Vec3::from_slice(m).length();
                let reach = diagonal * scale;
                let ahead = -root.dot(back);
                let larger = eye.map_or(1., |_| distance / ahead.max(0.02 * distance));
                let across = larger * (root.dot(right) + pan[0]);
                let down = larger * (pan[1] - root.dot(up));
                let seen = across.abs() <= edge[0] + reach * larger
                    && down.abs() <= edge[1] + reach * larger
                    && (eye.is_none() || ahead >= -reach);
                if m[15] != 0. && seen {
                    want.asset(*m, pixels * scale * larger, *route);
                }
            }

            // The meshes come in any order, so sort both by where they stand.
            let sorted = |mut list: Vec<[f32; 16]>| {
                list.sort_by_key(|m| [m[12], m[13], m[14], m[0]].map(f32::to_bits));
                list
            };
            let read = |t: &Transforms| t.read(&d, &q);
            assert_eq!(chosen.lower.is_some(), *route == Route::Reduced);
            let got = [
                (read(&chosen.far), want.far),
                (
                    chosen.lower.as_ref().map(read).unwrap_or_default(),
                    want.lower,
                ),
                (read(&chosen.full), want.meshes),
            ];
            for (level, (got, want)) in got.into_iter().enumerate() {
                assert_eq!(
                    got.len(),
                    want.len(),
                    "view {view}, {route:?} level {level}"
                );
                assert!(level == 1 && *route == Route::Direct || !want.is_empty());
                for (got, want) in sorted(got).iter().zip(sorted(want)) {
                    let fades = [got[3], want[3]];
                    assert!((fades[0] - fades[1]).abs() < 1e-4, "{fades:?}");
                    assert_eq!(got[..3], want[..3]);
                    assert_eq!(got[4..], want[4..]);
                    faded += usize::from(want[3] != 0.);
                }
            }
        }
    }
    assert!(faded > 0);
}

#[test]
fn a_device_bounds_how_many_copies_it_seats() {
    // 256 MiB hold more transforms than one dispatch reaches.
    let limits = Limits {
        max_storage_buffer_binding_size: 256 << 20,
        max_buffer_size: 1 << 30,
        max_compute_workgroups_per_dimension: 65535,
        ..Default::default()
    };
    assert_eq!(most_copies(&limits), 65535 * 64);
    let limits = Limits {
        max_buffer_size: 1 << 20,
        ..limits
    };
    assert_eq!(most_copies(&limits), (1 << 20) / 64);
}
