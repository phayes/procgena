use super::*;
use procgena_terrain::{
    TerrainRecipe,
    lookup::{Warp, region_on_ground},
};

/// The built-in Terrain recipe `key`, from Studio's library of built-in
/// recipes.
fn terrain(key: &str) -> TerrainRecipe {
    static LIBRARY: std::sync::LazyLock<procgena_core::library::Library> =
        std::sync::LazyLock::new(crate::recipes::builtin_library);
    (*LIBRARY.resolve::<TerrainRecipe>(key).unwrap()).clone()
}

/// Returns the Terrain preview's blended land. Panics for a Biome preview.
fn blended(ground: &Ground) -> &Land {
    match ground {
        Ground::Terrain(land) => land,
        Ground::Biome(_) => panic!("expected the land of a Terrain preview"),
    }
}

#[test]
#[ignore = "requires a GPU"]
fn terrain_edits_reach_the_gpu_and_export_the_committed_extent() {
    use super::super::Preview;
    use futures_lite::future::block_on;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&device, &queue).unwrap();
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
                None,
            )
            .unwrap();
        if recorded {
            queue.submit([encoder.finish()]);
        }
        recorded
    };
    let wait = || device.poll(PollType::wait_indefinitely()).unwrap();
    preview.terrain.extent = 0;
    // Replace a mountain job mid-slice with a drag on the same recipe.
    preview.main.specimen = Specimen::of(&terrain("mountains"));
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
            scene.key.recipe.value["base"]["mountains"]["height"],
            height
        );
        let land = blended(&scene.ground);
        assert_eq!(land.inside.base.mountains.height, height as f32);
        assert_eq!(land.outside.base.mountains.height, 350.);
        assert!(stage.read_vertices(&device, &queue, &scene.key, 1).is_err());
    }
    // Self uses the unsaved draft across the border. While held still,
    // a slider should never start refining or re-sample on release.
    preview.neighbour = None;
    assert!(tick(&mut stage, &preview, 700));
    let land = blended(&stage.scene.as_ref().unwrap().ground);
    assert_eq!(land.outside.base.mountains.height, 590.);
    assert!(!tick(&mut stage, &preview, 1000));
    preview.terrain.provisional = false;
    assert!(!tick(&mut stage, &preview, 1001));
    assert!(tick(&mut stage, &preview, 1200));
    wait();
    assert!(preview.terrain_stats().is_none());
    preview.main.specimen = Specimen::of(&terrain("plains"));
    let mut corners = Vec::new();
    let mut pivot = None;
    for (pass, elevation) in [-30., 93.].into_iter().enumerate() {
        std::sync::Arc::make_mut(&mut preview.main.specimen.value)["base"]["elevation"] =
            serde_json::json!(elevation);
        let key = preview.terrain_key();
        if let Some(last) = &stage.scene {
            assert!(last.key != key);
            assert!(preview.terrain_stats().is_none());
            assert!(stage.read_vertices(&device, &queue, &key, 1).is_err());
        }
        let start_ms = 1500 + pass as u64 * 100_000;
        assert!(tick(&mut stage, &preview, start_ms));
        assert_eq!(preview.terrain_progress(), Some((0, 4)));
        check_sea_level(&device, &queue, &stage, preview.terrain, elevation < 0.);
        if corners.is_empty() {
            check_orbit(&device, &queue, &stage, &preview);
        }
        for i in 0..5000 {
            tick(&mut stage, &preview, start_ms + 200 + 16 * i);
            wait();
            std::thread::sleep(std::time::Duration::from_millis(2));
            if preview.terrain_stats().is_some() {
                break;
            }
            assert!(stage.read_vertices(&device, &queue, &key, 1).is_err());
        }
        let report = preview.terrain_stats().unwrap().unwrap().mesh;
        assert_eq!(report.status, 2);
        let mut inspection = preview.clone();
        inspection.terrain.show_tags = true;
        assert!(tick(&mut stage, &inspection, start_ms + 90000));
        for i in 1..5000 {
            if stage.job.is_none() {
                break;
            }
            tick(&mut stage, &inspection, start_ms + 90000 + i);
            wait();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(stage.job.is_none());
        assert_supported(&device, &queue, &stage, 1);
        let pixels = |view| terrain_pixels(&device, &queue, &stage, view, [256, 192]);
        let normal = pixels(preview.terrain);
        // There are no sheer cliffs in this shallow patch. Even below
        // sea level, a filter with no matches must leave the base intact.
        inspection.terrain.tag_filter = 7;
        let tagged = pixels(inspection.terrain);
        assert!(*normal == *tagged, "non-matching faces were tinted");
        inspection.terrain.tag_filter = 12;
        let slopes = pixels(inspection.terrain);
        assert!(*tagged != *slopes, "slope overlay did not render");
        assert!(!tick(&mut stage, &inspection, start_ms + 95001));
        check_sea_level(&device, &queue, &stage, preview.terrain, elevation < 0.);
        if let Some(point) = pivot {
            // Raising this recipe by 123 m should carry the anchor with
            // the new surface while preserving its horizontal position.
            let mut pinned = preview.clone();
            pinned.terrain.pivot = Some(point);
            let mut encoder = device.create_command_encoder(&Default::default());
            stage.track_pivot(&device, &mut encoder, &pinned).unwrap();
            queue.submit([encoder.finish()]);
            wait();
            let mut view = pinned.terrain;
            view.accept_pivot(&pinned);
            let raised = view.pivot.unwrap();
            assert!((raised.y - point.y - 123.).abs() < 0.01);
            assert_eq!((raised.x, raised.z), (point.x, point.z));
        } else {
            pivot = Some(check_orbit(&device, &queue, &stage, &preview));
        }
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

    // The same preview also needs to mark actual zero crossings.
    let mut trench = terrain("mountains");
    trench.terrain.base.swells.height = -35.;
    trench.terrain.base.hills.height = -12.;
    trench.terrain.base.mountains.height = -285.;
    preview.main.specimen = Specimen::of(&trench);
    preview.terrain.extent = 4;
    preview.terrain.borders = false;
    // Only this view draws the line in its own colour.
    preview.terrain.mode = TerrainMode::Reference;
    assert!(tick(&mut stage, &preview, 250_000));
    let size = [768; 2];
    let rgba = terrain_pixels(&device, &queue, &stage, preview.terrain, size);
    let cyan = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|[r, g, b, _]| *r < 190 && *g > 225 && *b > 235)
        .count();
    assert!(
        cyan > 150 && cyan < 50_000,
        "zero contour has {cyan} pixels"
    );
    if let Some(path) = std::env::var_os("PROCGENA_SEA_LEVEL_IMAGE") {
        image::save_buffer(path, &rgba, size[0], size[1], image::ColorType::Rgba8).unwrap();
    }
}

// These small patches lie wholly on opposite sides of sea level. A
// threshold relative to the visible height range would affect both.
fn check_sea_level(d: &Device, q: &Queue, stage: &Stage, mut view: TerrainView, below: bool) {
    // The sky of the Beautiful view is as blue as the sea.
    view.mode = TerrainMode::Reference;
    view.set_map(true);
    let water = terrain_pixels(d, q, stage, view, [128; 2]);
    view.sea_level = false;
    let ground = terrain_pixels(d, q, stage, view, [128; 2]);
    if below {
        let i = (64 * 128 + 64) * 4;
        assert!(water[i + 2] > ground[i + 2] && water[i + 2] > water[i]);

        // Look along Z at 30 degrees with the origin centred. The far
        // edge of the 128 m patch projects 32 m above centre at sea
        // level. The bed is well below it, so tinting it cannot pass.
        view.yaw = 0.;
        view.pitch = std::f32::consts::FRAC_PI_6;
        view.pivot = Some(Vec4::W);
        let bed = terrain_pixels(d, q, stage, view, [128; 2]);
        view.sea_level = true;
        let surface = terrain_pixels(d, q, stage, view, [128; 2]);
        for x in 2..126 {
            let i = (32 * 128 + x) * 4;
            let above = i - 128 * 4;
            assert_eq!(&surface[above..above + 4], &bed[above..above + 4]);
            assert!(surface[i + 2] > bed[i + 2] + 20, "missing surface at x={x}");
            // The near cut starts at row 96 and extends to the seabed.
            let side = (102 * 128 + x) * 4;
            assert_ne!(
                &surface[side..side + 4],
                &bed[side..side + 4],
                "open side at x={x}"
            );
        }
    } else {
        assert!(*water == *ground, "land above 0 m was tinted");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn shallow_water_transmits_more_ground_detail_than_deep_water() {
    use super::super::Preview;
    use futures_lite::future::block_on;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d, &q).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    preview.terrain.extent = 0;
    preview.terrain.set_map(true);
    preview.terrain.provisional = true;
    preview.neighbour = None;
    // A grid line on the bed gives a known contrast change at both
    // depths. It should still be visible through shallow water.
    preview.terrain.zoom = 16.;
    let mut sample = |elevation| {
        let mut land = terrain("plains");
        land.terrain.base.elevation = elevation;
        preview.main.specimen = Specimen::of(&land);
        let mut encoder = d.create_command_encoder(&Default::default());
        assert!(
            stage
                .update(&d, &mut encoder, &preview, Instant::now(), [256; 2], None)
                .unwrap()
        );
        q.submit([encoder.finish()]);
        let render = |metre_grid| {
            terrain_pixels(
                &d,
                &q,
                &stage,
                TerrainView {
                    metre_grid,
                    ..preview.terrain
                },
                [256; 2],
            )
        };
        let lined = render(true);
        let plain = render(false);
        let contrast = lined
            .iter()
            .zip(plain.iter())
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum::<u64>();
        (plain[(128 * 256 + 128) * 4 + 1], contrast)
    };
    let (shallow, visible) = sample(-12.);
    let (deep, muted) = sample(-230.);
    assert!(shallow > deep + 35, "green at shelf {shallow}, deep {deep}");
    assert!(
        visible > 10_000 && visible > 2 * muted,
        "{visible} vs {muted}"
    );
}

#[test]
fn swap_and_self_preserve_the_edited_recipes_seed() {
    let active = Specimen::of(&terrain("mountains")).seeded(23);
    let outside = Specimen::of(&terrain("plains")).seeded(11);
    let mut view = TerrainView::default();
    let fixed = view.key(&active, Some(&outside));
    let elevations = |key: &TerrainKey| {
        let ground = key.ground().unwrap();
        let land = blended(&ground);
        (land.inside.base.elevation, land.outside.base.elevation)
    };
    assert_eq!(elevations(&fixed), (60., 10.));
    view.swap = true;
    let swapped = view.key(&active, Some(&outside));
    assert_eq!(swapped.seed, 23);
    assert_eq!(elevations(&swapped), (10., 60.));
    let matched = view.key(&active, None);
    assert_eq!(elevations(&matched), (60., 60.));
}

#[test]
fn region_and_wide_show_the_same_place_at_two_densities() {
    let mut view = TerrainView::default();
    let recipe = Specimen::of(&terrain("mountains")).seeded(1);
    let plains = Specimen::of(&terrain("plains"));
    let ground = view.key(&recipe, Some(&plains)).ground().unwrap();
    let region = ground.outline().unwrap();
    let grid = view.grid(&region);
    assert_eq!(grid.first.min_corner(), DVec2::splat(-2048.));
    assert_eq!(grid.first.step(), 16.);
    assert_eq!(grid.width * grid.depth, 16);
    view.zoom_at(0.9, [0.25, -0.2]);
    assert_eq!(view.span(), 8192);
    assert_eq!(view.grid(&region).first.step(), 32.);
    assert!((view.zoom - 1.8).abs() < 0.0001);
    assert!(view.pan.distance(Vec2::new(0.025, -0.02)) < 0.0001);
    let key = view.key(&recipe, Some(&plains));
    view.set_map(true);
    view.edges = true;
    view.borders = false;
    view.pan([0.1, 0.1]);
    view.zoom_at(1.5, [0., 0.]);
    assert!(view.key(&recipe, Some(&plains)) == key);
    let hills = Specimen::of(&terrain("rolling_hills"));
    let other = view.key(&recipe, Some(&hills));
    assert!(other != key);
    let ground = other.ground().unwrap();
    let land = blended(&ground);
    assert_eq!(land.outside.base, terrain("rolling_hills").terrain.base);
    assert_eq!(land.inside.base.mountains.height, 350.);
    // Changing the neighbour recipe should leave all borders in place.
    let again = ground.outline().unwrap();
    assert_eq!(again.centre, region.centre);
    assert_eq!(again.others, region.others);
}

#[test]
fn outline_measures_the_region_however_its_borders_wander() {
    let recipe = Specimen::of(&terrain("mountains")).seeded(3);
    for (amplitude, wavelength, octaves) in [(50., 400., 2), (2400., 2400., 4)] {
        let mut view = TerrainView::default();
        let plain = view.key(&recipe, None);
        view.warp = BorderWarp {
            amplitude,
            wavelength,
            octaves,
        };
        let key = view.key(&recipe, None);
        assert!((key == plain) == (view.warp == BorderWarp::default()));
        let ground = key.ground().unwrap();
        let outline = ground.outline().unwrap();

        // Estimate area by counting grid points inside the region, 40 m apart.
        let land = blended(&ground);
        let warp = Warp::new(3, &view.warp).unwrap();
        let region = |p| region_on_ground(land.graph(), &warp, p).unwrap();
        let home = region(DVec2::ZERO);
        let points = (-200..200).flat_map(|z| (-200..200).map(move |x| (x, z)));
        let held = points
            .filter(|&(x, z)| region(DVec2::new(x.into(), z.into()) * 40.) == home)
            .count();
        let area = held as f64 * 40_f64.powi(2) * 1e-6;
        assert!(
            (outline.area_km2 / area - 1.).abs() < 0.01,
            "{} km² for {area} km²",
            outline.area_km2
        );
        assert!((3..=12).contains(&outline.neighbours));

        // Check for gaps at corners. Only the outer ends of neighbouring
        // borders may have unmatched endpoints.
        let lines = || outline.centre.iter().chain(&outline.others);
        let mut ends = std::collections::HashMap::new();
        for p in lines().flat_map(|line| [line[0], line[line.len() - 1]]) {
            *ends.entry(p.to_array().map(f64::to_bits)).or_insert(0) += 1;
        }
        for p in outline.centre.iter().flatten() {
            assert!(ends[&p.to_array().map(f64::to_bits)] >= 2, "gap at {p}");
        }
    }
}

#[test]
fn extent_follows_the_actual_outline() {
    // Seed 104 extends 50 m beyond the nominal 4.096 km square.
    for seed in [0, 1, 5, 31, 104, 2718, 99999, u32::MAX] {
        let mut view = TerrainView::default();
        let recipe = Specimen::of(&terrain("mountains")).seeded(seed);
        let outline = view.key(&recipe, None).ground().unwrap().outline().unwrap();
        for extent in [TerrainView::REGION, TerrainView::WIDE] {
            view.extent = extent;
            let grid = view.grid(&outline);
            let low = grid.first.min_corner();
            let high = low + DVec2::new(grid.width.into(), grid.depth.into()) * grid.first.size();
            let others = if extent == TerrainView::REGION {
                &[]
            } else {
                outline.others.as_slice()
            };
            for p in outline.centre.iter().chain(others).flatten() {
                assert!(
                    p.cmpgt(low).all() && p.cmplt(high).all(),
                    "seed {seed}, point {p}"
                );
            }
        }
    }
}

/// Checks that borders appear in both map and orbit views. Set
/// `PROCGENA_BLEND_IMAGES` to an existing folder to save both views as PNGs
/// for each recipe pair.
#[test]
#[ignore = "requires a GPU"]
fn a_region_and_its_neighbours_are_drawn_blended() {
    use super::super::Preview;
    use futures_lite::future::block_on;
    use std::time::Duration;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d, &q).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    let folder = std::env::var_os("PROCGENA_BLEND_IMAGES").map(std::path::PathBuf::from);
    let size = [768; 2];
    let mut now = Instant::now();
    for (inside, outside) in [
        ("mountains", "rolling_hills"),
        ("islands", "shallow_ocean"),
        ("desert", "badlands"),
    ] {
        preview.main.specimen = Specimen::of(&terrain(inside)).seeded(1);
        preview.neighbour = Some(Specimen::of(&terrain(outside)));

        // Wait for validation results for the entire preview.
        for _ in 0..5000 {
            let mut encoder = d.create_command_encoder(&Default::default());
            now += Duration::from_millis(40);
            if stage
                .update(&d, &mut encoder, &preview, now, size, None)
                .unwrap()
            {
                q.submit([encoder.finish()]);
                d.poll(PollType::wait_indefinitely()).unwrap();
            }
            if preview.terrain_stats().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let stats = preview.terrain_stats().unwrap().unwrap();
        assert_eq!(stats.mesh.status, 2, "{inside} in {outside}");
        assert!(stats.region.neighbours >= 3);

        // Turning borders on should visibly change both views.
        for map in [true, false] {
            preview.terrain.set_map(map);
            let draw = |borders| {
                let view = TerrainView {
                    borders,
                    ..preview.terrain
                };
                terrain_pixels(&d, &q, &stage, view, size)
            };
            let (lined, plain) = (draw(true), draw(false));
            let changed = lined.iter().zip(plain.iter()).filter(|(a, b)| a != b);
            assert!(changed.count() > 1000, "{inside} in {outside}");
            if let Some(folder) = &folder {
                let name = format!(
                    "{inside}_in_{outside}_{}.png",
                    if map { "map" } else { "orbit" }
                );
                let path = folder.join(name);
                image::save_buffer(path, &lined, size[0], size[1], image::ColorType::Rgba8)
                    .unwrap();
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
    let mut stage = Stage::new(&d, &q).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    preview.main.specimen = Specimen::of(&terrain("mountains")).seeded(0);
    preview.neighbour = None;
    preview.terrain.set_map(true);
    let size = [768; 2];
    let mut now = Instant::now();
    let mut tick = |stage: &mut Stage, p: &Preview| {
        let mut encoder = d.create_command_encoder(&Default::default());
        now += Duration::from_millis(40);
        let recorded = stage.update(&d, &mut encoder, p, now, size, None).unwrap();
        if recorded {
            q.submit([encoder.finish()]);
            d.poll(PollType::wait_indefinitely()).unwrap();
        } else if stage.job.is_some() {
            std::thread::sleep(Duration::from_millis(2));
        }
        recorded
    };
    // Wait for the complete look-ahead batch to become resident.
    let mut base = None;
    let mut moved_during_prefetch = false;
    for _ in 0..5000 {
        tick(&mut stage, &preview);
        if let Some(detail) = preview.terrain_detail() {
            assert_eq!(detail.failed, 0);

            let job = stage.job.as_ref();
            if base.is_none() {
                // Before submission the queue follows the latest camera.
                let queued = job.unwrap();
                assert!(!queued.started());
                let centre = queued.request.unwrap();
                preview.terrain.pan([-0.3, 0.3]);
                tick(&mut stage, &preview);
                assert_ne!(stage.job.as_ref().unwrap().request, Some(centre));
                preview.terrain.fit();
            } else if !moved_during_prefetch && let Some(running) = job.filter(|j| j.started()) {
                // The very same pan must preserve a running prefetch.
                let centre = running.request.unwrap();
                preview.terrain.pan([-0.3, 0.3]);
                tick(&mut stage, &preview);
                assert_eq!(stage.job.as_ref().unwrap().request, Some(centre));
                preview.terrain.fit();
                moved_during_prefetch = true;
            }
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
    assert!(moved_during_prefetch);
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
    let in_flight = stage.job.as_ref().unwrap().request.unwrap();
    assert!(stage.job.as_ref().unwrap().started());
    // Jump over several levels, even though the old viewport still had
    // requests outstanding. All intermediate publications stay in budget.
    preview.terrain.zoom_at(8., [0., 0.]);
    let zoom_start = Instant::now();
    let mut steps = std::collections::BTreeSet::new();
    for _ in 0..5000 {
        tick(&mut stage, &preview);
        let detail = preview.terrain_detail().unwrap();
        assert_eq!(detail.failed, 0);
        assert!(detail.faces <= TRIANGLE_CAP);
        if !steps.contains(&1) && detail.labels.iter().any(|l| l.step == 1) {
            let Surface::Mesh(cache) = &stage.scene.as_ref().unwrap().surface else {
                panic!()
            };
            for z in -1..=0 {
                for x in -1..=0 {
                    assert!(cache.plan.draw.tiles.contains(&ChunkKey::new(x, z, 0)));
                }
            }
            eprintln!(
                "16× Mountains zoom reached 1 m at the centre in {:?}",
                zoom_start.elapsed()
            );
        }
        steps.extend(detail.labels.iter().map(|l| l.step));
        if detail.preparing.is_none() {
            break;
        }
    }
    // The off-centre batch from 2× must finish even though the 16×
    // view has a different highest priority and no longer draws it.
    let Surface::Mesh(cache) = &stage.scene.as_ref().unwrap().surface else {
        panic!()
    };
    for p in in_flight.parents() {
        assert!(
            p.children()
                .unwrap()
                .iter()
                .all(|c| cache.tiles.contains_key(c))
        );
    }
    assert_eq!(steps.into_iter().collect::<Vec<_>>(), [1, 2, 4, 8]);
    eprintln!("16× Mountains zoom settled in {:?}", zoom_start.elapsed());
    let near = preview.terrain_detail().unwrap();
    assert!(near.preparing.is_none());
    assert!(near.faces > 0 && near.labels.iter().all(|l| l.step == 1));
    assert!(!tick(&mut stage, &preview));
    // Switching between tag scopes keeps the same source snapshots.
    let mut tagged = preview.clone();
    tagged.terrain.show_tags = true;
    tagged.terrain.tag_scope = 2;
    assert!(tick(&mut stage, &tagged));
    for _ in 0..5000 {
        if stage.job.is_none() {
            break;
        }
        tick(&mut stage, &tagged);
    }
    assert!(stage.job.is_none());
    assert_supported(&d, &q, &stage, 5);
    let inherited = render(&stage, tagged.terrain);
    tagged.terrain.tag_scope = 1;
    assert!(!tick(&mut stage, &tagged));
    let local = render(&stage, tagged.terrain);
    assert_ne!(&inherited[..], &local[..]);
    check_tag_overlay(&d, &q, &stage, &tagged, size);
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
    // A pan, orbit, and automatic extent change may reorder the queue.
    // The running batch keeps its slots and reaches the larger cache.
    preview.terrain.zoom_at(4., [0., 0.]);
    assert!(tick(&mut stage, &preview));
    let active = stage.job.as_ref().unwrap().request.unwrap();
    preview.terrain.pan([0.23, -0.34]);
    preview.terrain.yaw = 1.;
    tick(&mut stage, &preview);
    assert_eq!(stage.job.as_ref().unwrap().request, Some(active));
    preview.terrain.set_map(true);
    preview.terrain.zoom_at(0.9, [0., 0.]);
    assert!(tick(&mut stage, &preview));
    assert_eq!(preview.terrain.extent, TerrainView::WIDE);
    assert!(preview.terrain_stats().is_none());
    assert!(stage.job.as_ref().unwrap().previous_extent);
    for _ in 0..5000 {
        tick(&mut stage, &preview);
        if preview.terrain_stats().is_some() {
            break;
        }
    }
    let wide = preview.terrain_stats().unwrap().unwrap();
    assert_eq!(wide.region.grid.first.step(), 32.);
    let Surface::Mesh(cache) = &stage.scene.as_ref().unwrap().surface else {
        panic!()
    };
    for p in active.parents() {
        assert!(
            p.children()
                .unwrap()
                .iter()
                .all(|c| cache.tiles.contains_key(c))
        );
    }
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
        let land = blended(&scene.ground);
        assert_eq!(land.inside.base.mountains.height, height);
        assert_eq!(land.outside.base.mountains.height, height);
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
        format: crate::preview::render::FORMAT,
        usage: TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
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

// Exercise exactly the same pick pass on the live height grid and the
// committed mesh. A 128 m square fits vertically in this 4:3 map.
fn check_orbit(d: &Device, q: &Queue, stage: &Stage, source: &super::super::Preview) -> Vec4 {
    let mut preview = source.clone();
    preview.terrain.set_map(true);
    let mut click = |view: &mut TerrainView, at| {
        view.pick_pivot(&preview, at);
        preview.terrain = *view;
        let mut encoder = d.create_command_encoder(&Default::default());
        assert!(stage.pick(d, &mut encoder, &preview, [800, 600]));
        assert!(!stage.pick(d, &mut encoder, &preview, [800, 600]));
        q.submit([encoder.finish()]);
        d.poll(PollType::wait_indefinitely()).unwrap();
        view.accept_pivot(&preview);
    };
    let mut view = source.terrain;
    view.set_map(true);
    let at = [0.135, -0.18];
    click(&mut view, at);
    let point = view.pivot.unwrap();
    assert!(
        (point.x - 0.135 * 128. * 4. / (3. * 0.94)).abs() < 0.001,
        "{point:?}"
    );
    assert!((point.z + 0.18 * 128. / 0.94).abs() < 0.001);
    assert!((point.w - 0.94).abs() < 0.0001);
    assert_eq!(view.pivot_position(), Some(at));
    // Background clicks must leave the previous pivot alone.
    click(&mut view, [0.49, 0.49]);
    assert_eq!(view.pivot.unwrap(), point);
    assert_eq!(view.pivot_position(), Some(at));
    // Re-pick after an oblique orbit. This fails if the height is
    // ignored or the screen-space offset was applied a second time.
    view.yaw = 1.2;
    view.pitch = 0.8;
    click(&mut view, at);
    assert!(view.pivot.unwrap().truncate().distance(point.truncate()) < 0.003);
    view.zoom_at(4., at);
    view.pan([-0.1, 0.12]);
    view.set_map(true);
    assert_eq!(view.zoom, 4.);
    let shifted = view.pivot_position().unwrap();
    assert!(Vec2::from(shifted).distance(Vec2::new(0.035, -0.06)) < 1e-5);
    click(&mut view, shifted);
    assert!(view.pivot.unwrap().truncate().distance(point.truncate()) < 0.003);
    view.fit();
    assert_eq!(view.pivot_position(), None);
    assert_eq!(view.pan, Vec2::ZERO);
    point
}

fn check_tag_overlay(
    d: &Device,
    q: &Queue,
    stage: &Stage,
    preview: &super::super::Preview,
    size: [u32; 2],
) {
    use procgena_terrain_gpu::{TagMeasures, TerrainTags, Vertex};

    let mut p = preview.clone();
    p.terrain.tag_scope = 0;
    let pixels = |v| terrain_pixels(d, q, stage, v, [256; 2]);
    for mode in [
        TerrainMode::Beautiful,
        TerrainMode::Reference,
        TerrainMode::Contours,
        TerrainMode::Wire,
    ] {
        let view = TerrainView {
            mode,
            tag_filter: 1,
            ..p.terrain
        };
        let plain = pixels(TerrainView {
            show_tags: false,
            ..view
        });
        let invisible = pixels(TerrainView {
            tag_opacity: 0,
            ..view
        });
        assert!(*plain == *invisible, "opacity zero in {mode:?}");
        let highlight = pixels(view);
        let opaque = pixels(TerrainView {
            tag_opacity: 100,
            ..view
        });
        let tinted = plain
            .as_chunks::<4>()
            .0
            .iter()
            .zip(highlight.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            (100..65000).contains(&tinted),
            "valley coverage {tinted} in {mode:?}"
        );
        assert!(*highlight != *opaque, "opacity did not affect {mode:?}");
    }
    if let Some(path) = std::env::var_os("PROCGENA_TERRAIN_TAG_IMAGE") {
        let rgba = terrain_pixels(d, q, stage, p.terrain, size);
        image::save_buffer(path, &rgba, size[0], size[1], image::ColorType::Rgba8).unwrap();
    }

    // Project the centroid of a known, multiply tagged face in the
    // positive quadrant into this centred, square map. Read the original
    // mesh and classifier directly for an independent expected result.
    let Surface::Mesh(cache) = &stage.scene.as_ref().unwrap().surface else {
        panic!()
    };
    let tile = &cache.tiles[&ChunkKey::new(0, 0, 0)];
    let tags = tile.tags.as_ref().unwrap();
    let read = |b: &Buffer| {
        let (tx, rx) = std::sync::mpsc::channel();
        util::DownloadBuffer::read_buffer(d, q, &b.slice(..), move |r| tx.send(r).unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        rx.recv().unwrap().unwrap()
    };
    let words = read(tags.faces());
    let count = bytemuck::pod_read_unaligned::<Info>(&read(tile.chunk.info()))
        .committed
        .faces;
    let (f, &word) = bytemuck::cast_slice::<_, TerrainTags>(&words)[..count as usize]
        .iter()
        .enumerate()
        .find(|(_, w)| w.local() != 0 && w.inherited() != 0 && w.combined().count_ones() >= 2)
        .unwrap();
    let indices = read(tile.chunk.indices());
    let vertices = read(tile.chunk.vertices());
    let ids = bytemuck::cast_slice::<_, [u32; 3]>(&indices[..count as usize * 12])[f];
    let [a, b, c] = ids.map(|id| {
        glam::Vec3::from(bytemuck::cast_slice::<_, Vertex>(&vertices)[id as usize].position)
    });
    let centre = (a + b + c) / 3.;
    let at =
        Some([centre.x, centre.z].map(|v| v * 0.94 * p.terrain.zoom / p.terrain.span() as f32));
    let measures = read(tags.measures());
    let cell = (centre.x / 4.) as usize + 16 * (centre.z / 4.) as usize;
    let m = bytemuck::cast_slice::<_, TagMeasures>(&measures)[cell];

    assert!(p.terrain_hover(at).is_none());
    assert!(p.needs_terrain_hover());
    let mut encoder = d.create_command_encoder(&Default::default());
    assert!(stage.inspect(d, &mut encoder, &p, size, false));
    assert!(!stage.inspect(d, &mut encoder, &p, size, false));
    q.submit([encoder.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    let hit = p.terrain_hover(at).unwrap();
    assert_eq!(hit.tags, word);
    assert_eq!(hit.step, 1);
    assert!(!hit.root);
    assert!((hit.height - centre.y).abs() < 0.01);
    assert!((hit.value - m.slope2.sqrt().atan().to_degrees()).abs() < 0.02);
    assert!(!p.needs_terrain_hover());
    // Changing the overlay and leaving before completion must discard
    // the first result, even if the pointer later returns to this point.
    p.terrain.tag_filter = 15;
    assert!(p.terrain_hover(at).is_none());
    let mut encoder = d.create_command_encoder(&Default::default());
    assert!(stage.inspect(d, &mut encoder, &p, size, false));
    p.terrain_hover(None);
    q.submit([encoder.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    assert!(p.terrain_hover(at).is_none());
    let mut encoder = d.create_command_encoder(&Default::default());
    assert!(stage.inspect(d, &mut encoder, &p, size, false));
    q.submit([encoder.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    assert!((p.terrain_hover(at).unwrap().value - m.relief).abs() < 0.01);
    p.terrain_hover(None);
}

fn assert_supported(d: &Device, q: &Queue, stage: &Stage, levels: usize) {
    use procgena_terrain_gpu::{ContextGrid, TerrainTags};
    let Surface::Mesh(cache) = &stage.scene.as_ref().unwrap().surface else {
        panic!()
    };
    assert!(!cache.plan.draw.tiles.is_empty());
    for k in &cache.plan.draw.tiles {
        let tags = cache.tiles[k].tags.as_ref().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        util::DownloadBuffer::read_buffer(d, q, &tags.contexts().slice(..), move |r| {
            tx.send(r).unwrap()
        });
        d.poll(PollType::wait_indefinitely()).unwrap();
        let buffer = rx.recv().unwrap().unwrap();
        let sources = bytemuck::cast_slice::<_, ContextGrid>(&buffer);
        assert_eq!(sources.len(), levels);
        for source in sources {
            assert!(
                source.revisions.iter().all(|&r| r != 0),
                "{k:?} {:?}",
                source.revisions
            );
            assert!(source.cells.iter().all(|&c| c & TerrainTags::PENDING == 0));
        }
    }
}

impl Stage {
    // Exercise the idle worker before the close-up draw. At this size the
    // ordinary Terrain camera would never demand one-metre samples.
    pub(in crate::preview) fn check_biome_cache(
        &mut self,
        d: &Device,
        q: &Queue,
        region: &Arc<Region>,
        view: View,
        size: [u32; 2],
    ) {
        use super::super::Preview;
        use std::time::Duration;
        let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
        preview.view = view;
        let mut now = Instant::now();
        let mut tick = |stage: &mut Stage, p: &Preview| {
            now += Duration::from_millis(160);
            let mut e = d.create_command_encoder(&Default::default());
            let land = Some((region, None));
            if stage.update(d, &mut e, p, now, size, land).unwrap() {
                q.submit([e.finish()]);
                d.poll(PollType::wait_indefinitely()).unwrap();
            } else if stage.active() {
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let key = ChunkKey::new(0, 0, 0);
        let tile = |stage: &Stage| {
            let Surface::Mesh(cache) = &stage.scene().unwrap().surface else {
                return None;
            };
            assert!(cache.failed.is_empty());
            assert!(cache.plan.draw.faces <= TRIANGLE_CAP);
            cache
                .plan
                .draw
                .tiles
                .contains(&key)
                .then(|| cache.tiles[&key].chunk.vertices().clone())
        };
        for _ in 0..5000 {
            tick(self, &preview);
            if tile(self).is_some() || !self.active() {
                break;
            }
        }
        let original = tile(self).expect("idle camera should reach 1 m");
        // The mesh stands on the same ground as placement, including at
        // the finest level.
        let (tx, rx) = std::sync::mpsc::channel();
        let bytes = size_of::<procgena_terrain_gpu::Vertex>() as u64;
        util::DownloadBuffer::read_buffer(d, q, &original.slice(..bytes), move |r| {
            tx.send(r).unwrap()
        });
        d.poll(PollType::wait_indefinitely()).unwrap();
        let buffer = rx.recv().unwrap().unwrap();
        let [x, height, z] = bytemuck::from_bytes::<procgena_terrain_gpu::Vertex>(&buffer).position;
        let p = key.min_corner() + DVec2::new(x.into(), z.into());
        assert!((region.height(p) - height).abs() < 0.002);

        // A colour layer, zoom and return must reuse the actual allocation.
        for zoom in [360., 1.] {
            preview.view = view;
            preview.view.zoom = zoom;
            preview.view.pan = view.pan.map(|v| v * zoom);
            preview.view.coverage = zoom > 1.;
            tick(self, &preview);
            assert_eq!(tile(self).as_ref(), Some(&original));
        }
        assert!(preview.terrain_stats().is_none());
    }
}
