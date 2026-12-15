use super::*;
use procgena_terrain::TerrainPreset;

#[test]
#[ignore = "requires a GPU"]
fn terrain_edits_reach_the_gpu_and_export_the_committed_extent() {
    use super::super::Preview;
    use futures_lite::future::block_on;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&device).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    let start = Instant::now();
    let tick = |stage: &mut Stage, preview: &Preview, ms| {
        let mut encoder = device.create_command_encoder(&Default::default());
        let recorded = stage
            .update(
                &device,
                &mut encoder,
                preview,
                start + std::time::Duration::from_millis(ms),
                [800, 600],
            )
            .unwrap();
        if recorded {
            queue.submit([encoder.finish()]);
        }
        recorded
    };
    let wait = || device.poll(PollType::wait_indefinitely()).unwrap();
    preview.terrain.extent = 0;
    // Replace a mountain job mid-slice with a drag on the same preset.
    preview.main.specimen = Specimen::of(TerrainPreset::mountains());
    preview.neighbour = Some(preview.main.specimen.clone());
    assert!(tick(&mut stage, &preview, 0));
    assert!(tick(&mut stage, &preview, 200));
    preview.terrain.provisional = true;
    for height in [500., 590.] {
        std::sync::Arc::make_mut(&mut preview.main.specimen.value)["base"]["mountains"]["height"] =
            serde_json::json!(height);
        assert!(tick(&mut stage, &preview, height as u64));
        let scene = stage.scene.as_ref().unwrap();
        assert_eq!(
            scene.key.preset.value["base"]["mountains"]["height"],
            height
        );
        assert_eq!(scene.neighbourhood.neighbours.base.mountains.height, 350.);
        assert!(stage.read_vertices(&device, &queue, &scene.key, 1).is_err());
    }
    // Self uses the unsaved draft across the border. While held still,
    // a slider should never start refining or re-sample on release.
    preview.neighbour = None;
    assert!(tick(&mut stage, &preview, 700));
    assert_eq!(
        stage
            .scene
            .as_ref()
            .unwrap()
            .neighbourhood
            .neighbours
            .base
            .mountains
            .height,
        590.
    );
    assert!(!tick(&mut stage, &preview, 1000));
    preview.terrain.provisional = false;
    assert!(!tick(&mut stage, &preview, 1001));
    assert!(tick(&mut stage, &preview, 1200));
    wait();
    assert!(preview.terrain_stats().is_none());
    preview.main.specimen = Specimen::of(TerrainPreset::plains());
    let mut corners = Vec::new();
    for elevation in [10., 133.] {
        std::sync::Arc::make_mut(&mut preview.main.specimen.value)["base"]["elevation"] =
            serde_json::json!(elevation);
        let key = preview.terrain_key();
        if let Some(last) = &stage.scene {
            assert!(last.key != key);
            assert!(preview.terrain_stats().is_none());
            assert!(stage.read_vertices(&device, &queue, &key, 1).is_err());
        }
        let start_ms = 1500 + elevation as u64 * 1000;
        assert!(tick(&mut stage, &preview, start_ms));
        assert_eq!(preview.terrain_progress(), Some((0, 4)));
        for i in 0..500 {
            tick(&mut stage, &preview, start_ms + 200 + 16 * i);
            wait();
            if preview.terrain_stats().is_some() {
                break;
            }
            assert!(stage.read_vertices(&device, &queue, &key, 1).is_err());
        }
        let report = preview.terrain_stats().unwrap().unwrap().mesh;
        assert_eq!(report.status, 2);
        let bytes = stage
            .read_vertices(&device, &queue, &key, report.faces)
            .unwrap();
        let vertices: &[procgena_gpu::Vertex] = bytemuck::cast_slice(&bytes);
        assert!(vertices.iter().all(|v| {
            v.part == 1 && v.normal[1] > 0.9 && v.colour.iter().all(|&c| c > 0. && c <= 1.)
        }));
        // The projected areas of the oriented triangles must cover all
        // four tiles exactly once, including the negative world quadrant.
        let mut area = 0.;
        for triangle in vertices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|v| glam::Vec3::from(v.position));
            let twice = (b - a).cross(c - a).y;
            assert!(twice > 0.);
            area += 0.5 * twice;
        }
        assert_eq!(area, 128. * 128.);
        for x in [-64., 64.] {
            for z in [-64., 64.] {
                let v = vertices
                    .iter()
                    .find(|v| v.position[0] == x && v.position[2] == z)
                    .unwrap();
                corners.push(v.position[1]);
            }
        }
    }
    for i in 0..4 {
        assert!((corners[i + 4] - corners[i] - 123.).abs() < 0.001);
    }
    // A drag that returns to the same exact value still can't export.
    preview.terrain.provisional = true;
    assert!(preview.terrain_stats().is_none());
    assert!(
        preview
            .export(preview.main.specimen.clone(), "test.obj".into())
            .is_err()
    );
}

#[test]
fn swap_and_self_preserve_the_edited_presets_seed() {
    let active = Specimen::of(TerrainPreset::mountains()).seeded(23);
    let outside = Specimen::of(TerrainPreset::plains()).seeded(11);
    let mut view = TerrainView::default();
    let fixed = view.key(&active, Some(&outside));
    assert_eq!(
        fixed.neighbourhood().unwrap().neighbours.base.elevation,
        10.
    );
    view.swap = true;
    let swapped = view.key(&active, Some(&outside));
    assert_eq!(swapped.seed, 23);
    assert_eq!(
        swapped.neighbourhood().unwrap().neighbours.base.elevation,
        60.
    );
    assert_eq!(
        presets::terrain(&swapped.preset).unwrap().base.elevation,
        10.
    );
    let matched = view.key(&active, None);
    assert_eq!(
        matched.neighbourhood().unwrap().neighbours.base.elevation,
        60.
    );
    assert_eq!(
        presets::terrain(&matched.preset).unwrap().base.elevation,
        60.
    );
}

#[test]
fn region_and_wide_show_the_same_place_at_two_densities() {
    let mut view = TerrainView::default();
    let preset = Specimen::of(TerrainPreset::mountains()).seeded(1);
    let plains = Specimen::of(TerrainPreset::plains());
    let region = view.key(&preset, Some(&plains)).neighbourhood().unwrap();
    let grid = view.grid(&region);
    assert_eq!(grid.first.min_corner(), DVec2::splat(-2048.));
    assert_eq!(grid.first.step(), 16.);
    assert_eq!(grid.width * grid.depth, 16);
    view.zoom_at(0.9, [0.25, -0.2]);
    assert_eq!(view.span(), 8192);
    assert_eq!(view.grid(&region).first.step(), 32.);
    assert!((view.zoom - 1.8).abs() < 0.0001);
    assert!(view.pan.distance(Vec2::new(0.025, -0.02)) < 0.0001);
    let key = view.key(&preset, Some(&plains));
    view.set_map(true);
    view.edges = true;
    view.borders = false;
    view.pan([0.1, 0.1]);
    view.zoom_at(1.5, [0., 0.]);
    assert!(view.key(&preset, Some(&plains)) == key);
    let hills = Specimen::of(TerrainPreset::rolling_hills());
    let other = view.key(&preset, Some(&hills));
    assert!(other != key);
    let ring = other.neighbourhood().unwrap();
    assert_eq!(
        ring.neighbours.base,
        TerrainPreset::rolling_hills().terrain.base
    );
    assert_eq!(ring.centre().edges.len(), 5);
    assert_eq!(
        presets::terrain(&other.preset)
            .unwrap()
            .base
            .mountains
            .height,
        350.
    );
}

#[test]
fn area_in_square_kilometres_handles_warped_edges_and_both_windings() {
    let mut polygon = [
        (0., 0.),
        (1000., 0.),
        (1000., 2000.),
        (500., 1500.),
        (0., 2000.),
    ]
    .map(|(x, y)| DVec2::new(x, y));
    assert_eq!(area_km2(&polygon), 1.75);
    polygon.reverse();
    assert_eq!(area_km2(&polygon), 1.75);
}

#[test]
fn extent_follows_the_actual_outline() {
    // Seed 104 extends 50 m beyond the nominal 4.096 km square.
    for seed in [0, 1, 5, 31, 104, 2718, 99999, u32::MAX] {
        let mut view = TerrainView::default();
        let preset = Specimen::of(TerrainPreset::mountains()).seeded(seed);
        let ring = view.key(&preset, None).neighbourhood().unwrap();
        for extent in [TerrainView::REGION, TerrainView::WIDE] {
            view.extent = extent;
            let grid = view.grid(&ring);
            let low = grid.first.min_corner();
            let high = low + DVec2::new(grid.width.into(), grid.depth.into()) * grid.first.size();
            let regions = if extent == TerrainView::REGION {
                &ring.regions()[..1]
            } else {
                ring.regions()
            };
            for region in regions {
                let Boundary::Polygon(pts) = &region.boundary else {
                    panic!()
                };
                for p in pts {
                    assert!(
                        p.cmpgt(low).all() && p.cmplt(high).all(),
                        "seed {seed}, point {p}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn mountains_prepare_zoom_and_discard_obsolete_detail() {
    use super::super::Preview;
    use futures_lite::future::block_on;
    use std::time::Duration;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    preview.main.specimen = Specimen::of(TerrainPreset::mountains()).seeded(0);
    preview.neighbour = None;
    preview.terrain.set_map(true);
    let size = [768; 2];
    let mut now = Instant::now();
    let mut tick = |stage: &mut Stage, p: &Preview| {
        let mut encoder = d.create_command_encoder(&Default::default());
        now += Duration::from_millis(40);
        let recorded = stage.update(&d, &mut encoder, p, now, size).unwrap();
        if recorded {
            q.submit([encoder.finish()]);
            d.poll(PollType::wait_indefinitely()).unwrap();
        }
        recorded
    };
    // Wait for the complete look-ahead batch to become resident.
    let mut base = None;
    for _ in 0..3500 {
        tick(&mut stage, &preview);
        if let Some(detail) = preview.terrain_detail() {
            assert_eq!(detail.failed, 0);

            let first = base.get_or_insert(detail.faces);
            assert_eq!(detail.faces, *first);
            assert!(detail.labels.iter().all(|l| l.step == 16));
            if detail.labels.iter().any(|l| l.cached == 8) {
                assert_eq!(detail.preparing, None);
                break;
            }
            assert_eq!(detail.preparing, Some(true));
        }
    }
    let warm = preview.terrain_detail().unwrap();
    assert_eq!(warm.labels.iter().filter(|l| l.cached == 8).count(), 4);
    let key = preview.terrain_key();
    let faces = preview.terrain_stats().unwrap().unwrap().mesh.faces;
    let before = stage.read_vertices(&d, &q, &key, faces).unwrap();
    // A ready group becomes visible at once. The remaining parents
    // cover their own areas, with joins on both world axes.
    preview.terrain.zoom_at(2., [0., 0.]);
    tick(&mut stage, &preview);
    let detail = preview.terrain_detail().unwrap();
    assert!(detail.labels.iter().any(|l| l.step == 8));
    assert!(detail.labels.iter().any(|l| l.step == 16));
    assert!(detail.faces <= TRIANGLE_CAP);
    assert_eq!(detail.preparing, Some(false));
    let scene = stage.scene.as_ref().unwrap();
    let Surface::Mesh(cache) = &scene.surface else {
        panic!()
    };
    assert!(!cache.plan.draw.joins.is_empty());
    let render = |stage: &Stage, view| terrain_pixels(&d, &q, stage, view, size);
    let rgba = render(&stage, preview.terrain);
    let without_grid = render(
        &stage,
        TerrainView {
            metre_grid: false,
            ..preview.terrain
        },
    );
    assert!(
        *rgba == *without_grid,
        "the metre grid should fade out at region scale"
    );
    let colours = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| (v[0], v[1], v[2]))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(colours.len() > 256);
    if let Some(path) = std::env::var_os("PROCGENA_TERRAIN_IMAGE") {
        image::save_buffer(path, &rgba, size[0], size[1], image::ColorType::Rgba8).unwrap();
    }
    // Jump over several levels, even though the old viewport still had
    // requests outstanding. All intermediate publications stay in budget.
    preview.terrain.zoom_at(8., [0., 0.]);
    let mut steps = std::collections::BTreeSet::new();
    for _ in 0..5000 {
        tick(&mut stage, &preview);
        let detail = preview.terrain_detail().unwrap();
        assert_eq!(detail.failed, 0);
        assert!(detail.faces <= TRIANGLE_CAP);
        steps.extend(detail.labels.iter().map(|l| l.step));
        if detail.preparing.is_none() {
            break;
        }
    }
    assert_eq!(steps.into_iter().collect::<Vec<_>>(), [1, 2, 4, 8]);
    let near = preview.terrain_detail().unwrap();
    assert!(near.preparing.is_none());
    assert!(near.faces > 0 && near.labels.iter().all(|l| l.step == 1));
    assert!(!tick(&mut stage, &preview));
    // In a panned close-up the grid must stay on integer world X/Z,
    // including across the boundaries between four central tiles.
    preview.terrain.borders = false;
    preview
        .terrain
        .zoom_at(24. * 4096. / (0.94 * 768. * 16.), [0., 0.]);
    preview.terrain.pan([5.5 / 768., -3.5 / 768.]);
    assert!(!tick(&mut stage, &preview));
    let close = render(&stage, preview.terrain);
    let plain = render(
        &stage,
        TerrainView {
            metre_grid: false,
            ..preview.terrain
        },
    );
    check_grid(&close, &plain);
    if let Some(path) = std::env::var_os("PROCGENA_TERRAIN_GRID_IMAGE") {
        image::save_buffer(path, &close, size[0], size[1], image::ColorType::Rgba8).unwrap();
    }
    let after = stage.read_vertices(&d, &q, &key, faces).unwrap();
    assert_eq!(&*before, &*after);
    preview.terrain.fit();
    assert!(!tick(&mut stage, &preview));
    let far = preview.terrain_detail().unwrap();
    assert_eq!(far.faces, base.unwrap());
    assert!(far.labels.iter().any(|l| l.step == 16 && l.cached == 1));
    preview.terrain.zoom_at(16., [0., 0.]);
    assert!(!tick(&mut stage, &preview));
    assert_eq!(preview.terrain_detail().unwrap().faces, near.faces);
    preview.terrain.fit();
    // Pre-empt a finer batch under Self, then hold a slider stationary.
    preview.terrain.zoom_at(4., [0., 0.]);
    for _ in 0..10 {
        if tick(&mut stage, &preview) {
            break;
        }
    }
    assert!(stage.job.as_ref().unwrap().request.is_some());
    preview.terrain.provisional = true;
    for height in [425., 650.] {
        std::sync::Arc::make_mut(&mut preview.main.specimen.value)["base"]["mountains"]["height"] =
            serde_json::json!(height);
        assert!(tick(&mut stage, &preview));
        assert!(!tick(&mut stage, &preview));
        assert!(preview.terrain_detail().is_none());
        assert!(preview.terrain_stats().is_none());
        let scene = stage.scene.as_ref().unwrap();
        assert_eq!(scene.neighbourhood.neighbours.base.mountains.height, height);
        assert!(stage.read_vertices(&d, &q, &key, faces).is_err());
    }
}

fn terrain_pixels(
    d: &Device,
    q: &Queue,
    stage: &Stage,
    view: TerrainView,
    size: [u32; 2],
) -> util::DownloadBuffer {
    let scene = stage.scene.as_ref().unwrap();
    let target = Target::new(d, size);
    let output = d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let mut encoder = d.create_command_encoder(&Default::default());
    stage.render(
        d,
        &mut encoder,
        scene,
        Frame {
            target: &target,
            output: &output.create_view(&Default::default()),
            view,
            shadow: &stage.shadow,
            rebuild: true,
        },
    );
    let pixels = d.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(size[0] * size[1] * 4),
        usage: BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &pixels,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: None,
            },
        },
        output.size(),
    );
    q.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    util::DownloadBuffer::read_buffer(d, q, &pixels.slice(..), move |r| tx.send(r).unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap()
}

fn check_grid(grid: &[u8], plain: &[u8]) {
    // Map projection places the origin at pixel (389,380) with 24 pixels
    // per metre, and an antialiased fringe up to one pixel on each side.
    let mut lines = 0;
    let mut hits = 0;
    let mut interior = 0;
    for (i, (a, b)) in grid
        .as_chunks::<4>()
        .0
        .iter()
        .zip(plain.as_chunks::<4>().0)
        .enumerate()
    {
        let x = (i % 768).abs_diff(389) % 24;
        let y = (i / 768).abs_diff(380) % 24;
        if x == 0 || y == 0 {
            lines += 1;
            hits += usize::from(a != b);
        } else if (2..=22).contains(&x) && (2..=22).contains(&y) && a != b {
            interior += 1;
        }
    }
    assert!(
        hits * 100 > lines * 95,
        "{hits} visible grid pixels of {lines}"
    );
    assert_eq!(interior, 0, "the grid changed shading between lines");
}

#[test]
fn all_extents_can_frame_a_few_metres_around_the_pointer() {
    for extent in 0..=TerrainView::WIDE {
        let mut view = TerrainView {
            extent,
            ..Default::default()
        };
        view.set_map(true);
        let pointer = [0.125, -0.25];
        view.zoom_at(10000., pointer);
        assert_eq!(view.extent, extent);
        assert_eq!(view.span() as f32 / view.zoom, 4.);
        let point = Vec2::from(pointer);
        assert!(((point - view.pan) / view.zoom - point).length() < 1e-5);
        view.fit();
        assert_eq!(view.zoom, 1.);
        assert_eq!(view.pan, Vec2::ZERO);
    }
}
