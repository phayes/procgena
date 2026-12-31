use super::{
    Model, Placed, Viewer,
    model::{Textures, bake, kinds},
};
use crate::preview::{
    Subject,
    ecotope::{Prepared, Scene, Upload},
    grow, grow_to_show,
    maps::Maps,
    render::{Frame, LodletsView, PRESETS, Pick, Stage, Target, View},
    viewed,
};
use crate::recipes::{self, ECOTOPE};
use ::lodlets::{ModelFile, ViewQuality};
use futures_lite::future::block_on;
use glam::{Mat4, Vec3};
use image::RgbaImage;
use lodlets_wgpu::draw::HandoffMode;
use procgena_gpu::{Generator, GpuMesh, Specimen};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, mpsc::channel},
    time::{Duration, Instant},
};
use wgpu::*;

/// A device with everything the adapter offers, as Bevy gives Studio.
pub fn device() -> (Device, Queue) {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let options = DeviceDescriptor {
        required_features: adapter.features() - Features::MAPPABLE_PRIMARY_BUFFERS,
        required_limits: adapter.limits(),
        // SAFETY: a failure can only affect this test.
        experimental_features: unsafe { ExperimentalFeatures::enabled() },
        ..Default::default()
    };
    block_on(adapter.request_device(&options)).unwrap()
}

/// What to draw of an Ecotope, besides its floor.
#[derive(Clone, Copy, PartialEq)]
enum Content {
    Nothing,
    /// The full meshes and cards that stand in for models while they bake.
    Meshes,
    Models,
}

/// Draws an Ecotope as Studio's viewer does.
struct Shoot {
    gpu: (Device, Queue),
    stage: Stage,
    viewer: Viewer,
    scene: Scene,
}

impl Shoot {
    /// Places the built-in Ecotope `key`, and waits for its models.
    fn new(key: &str) -> Self {
        let (d, q) = device();
        let generator = Arc::new(Generator::new(&d));
        let mut stage = Stage::new(&d);
        let mut viewer = Viewer::new(&d, &q, generator.clone());
        let library = stage.maps.library().clone();
        let layer = procgena_core::library::Layer::BuiltIn;
        let spec = recipes::resolve(&library, ECOTOPE, key, layer).unwrap();

        let subject = Subject::alone(spec);
        let data = Prepared::new(&subject, None, Default::default(), false).unwrap();
        let mut encoder = d.create_command_encoder(&Default::default());
        let upload = Upload {
            device: &d,
            queue: &q,
            encoder: &mut encoder,
            generator: &generator,
            stage: &mut stage,
        };
        let scene = Scene::upload(upload, &subject, None, data).unwrap();
        q.submit([encoder.finish()]);

        let start = Instant::now();
        scene.request_models(&mut viewer.models, &library).unwrap();
        while scene.bakes().0 > 0 || scene.measuring() || stage.maps.waiting() {
            d.poll(PollType::Poll).unwrap();
            let (loaded, error) = stage.maps.poll(&d, &q);
            assert_eq!(error, None);
            if loaded {
                let mut encoder = d.create_command_encoder(&Default::default());
                scene.refresh_bakes(&d, &q, &mut encoder, &mut stage, None);
                q.submit([encoder.finish()]);
            }
            assert!(start.elapsed().as_secs() < 600, "{key}: too slow");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(scene.bakes().1, Vec::<&str>::new());
        eprintln!("{key}: models ready after {:?}", start.elapsed());
        let gpu = (d, q);
        Self {
            gpu,
            stage,
            viewer,
            scene,
        }
    }

    /// Draws frames until the picture settles, and also returns the number of
    /// the group at `pick`.
    fn draw(
        &mut self,
        size: [u32; 2],
        view: View,
        pick: Option<[f32; 2]>,
        content: Content,
    ) -> (RgbaImage, Option<u32>) {
        let (d, q) = &self.gpu;
        let output = crate::preview::tests::readable_output(d, size);
        self.viewer.resize(d, size);
        self.viewer.refresh();
        let objects = match content {
            Content::Models => self.scene.objects(None),
            _ => vec![],
        };
        self.viewer.show(&objects);
        let (tx, rx) = channel();
        let mut pick = pick.map(|at| Pick {
            at,
            done: Box::new(move |id, _| tx.send(id).unwrap()),
        });
        let start = Instant::now();
        let (mut frames, mut first) = (0, Duration::ZERO);
        while !self.viewer.settled() {
            let mut encoder = d.create_command_encoder(&Default::default());
            let batches = match content {
                Content::Nothing => vec![],
                // Studio only needs the meshes of models to find what was clicked.
                Content::Models if pick.is_none() => {
                    let scene = &self.scene;
                    scene.batches_without_models(d, &mut encoder, view, size)
                }
                _ => self.scene.batches(d, &mut encoder, view, size),
            };
            let drawn = self.stage.draw_scene(
                (d, q),
                &mut encoder,
                &batches,
                &mut self.viewer,
                &output.create_view(&Default::default()),
                view,
                pick.take(),
                Frame::Ecotope,
            );
            drawn.unwrap();
            q.submit([encoder.finish()]);
            d.poll(PollType::wait_indefinitely()).unwrap();
            if frames == 0 {
                first = start.elapsed();
            }
            frames += 1;
            assert!(frames < 2000, "the picture never settles");
        }
        let time = start.elapsed().as_secs_f32() * 1000. / frames as f32;
        eprintln!("  {frames} frames of {time:.1} ms, the first {first:.0?}");
        if let Some(drawn) = self.viewer.drawn().filter(|_| !objects.is_empty()) {
            let [camera, shadow] = drawn.voxels;
            let millions = drawn.meshlets.triangles as f32 * 1e-6;
            eprintln!("    {millions:.1} M triangles, {camera} + {shadow} voxel parts");
        }
        (read(d, q, &output), rx.try_recv().ok())
    }
}

/// Reads a picture back.
pub fn read(d: &Device, q: &Queue, texture: &Texture) -> RgbaImage {
    let (width, height) = (texture.width(), texture.height());
    let row = (4 * width).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = d.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = d.create_command_encoder(&Default::default());
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: None,
    };
    let to = TexelCopyBufferInfo {
        buffer: &buffer,
        layout,
    };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), to, texture.size());
    q.submit([encoder.finish()]);
    buffer.map_async(MapMode::Read, .., |result| result.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.get_mapped_range(..).unwrap();
    let rows = bytes.chunks(row as usize);
    let bytes: Vec<u8> = rows
        .flat_map(|r| &r[..4 * width as usize])
        .copied()
        .collect();
    RgbaImage::from_raw(width, height, bytes).unwrap()
}

/// The pixels that show something other than in the picture of an empty scene.
fn covered(picture: &RgbaImage, empty: &RgbaImage) -> Vec<[u32; 2]> {
    let pairs = picture.enumerate_pixels().zip(empty.pixels());
    pairs
        .filter(|((_, _, a), b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 16))
        .map(|((x, y, _), _)| [x, y])
        .collect()
}

/// The average linear colour of the pixels where both pictures show something
/// other than the empty scene.
fn colours(pictures: [&RgbaImage; 2], empty: &RgbaImage) -> [Vec3; 2] {
    let linear = |c: u8| (f32::from(c) / 255.).powf(2.2);
    let (mut sums, mut count) = ([Vec3::ZERO; 2], 0.);
    for (x, y, e) in empty.enumerate_pixels() {
        let own = pictures.map(|picture| picture.get_pixel(x, y));
        if own.iter().all(|p| (0..3).any(|c| p[c].abs_diff(e[c]) > 16)) {
            for (sum, p) in sums.iter_mut().zip(own) {
                *sum += Vec3::new(linear(p[0]), linear(p[1]), linear(p[2]));
            }
            count += 1.;
        }
    }
    sums.map(|sum| sum / count)
}

/// Give the real developer one pixel with known light. A second, weaker
/// estimate of the same shade must leave the picture alone.
#[test]
#[ignore = "requires a GPU"]
fn overlapping_shadows_count_once() {
    use crate::preview::{
        develop::{Developer, Exposure, onto},
        render::{CameraUniform, FORMAT, Mode},
        tests::readable_output,
    };
    use wgpu::util::DeviceExt;

    let (d, q) = device();
    let mode = Mode::Beautiful;
    let camera = CameraUniform::parallel([1, 1], mode, Mat4::IDENTITY);
    let buffer = d.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::bytes_of(&camera),
        usage: BufferUsages::UNIFORM,
    });
    let camera = BufferBinding {
        buffer: &buffer,
        offset: 0,
        size: BufferSize::new(buffer.size()),
    };
    let developer = Developer::new(&d, FORMAT);
    let exposure = Exposure::new(&d, [1, 1], 1);
    let output = readable_output(&d, [1, 1]);
    let pixel = |mapped, sky, sun| {
        let mut encoder = d.create_command_encoder(&Default::default());
        let clear = |encoder: &mut CommandEncoder, view: &TextureView, colour| {
            encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(onto(view, LoadOp::Clear(colour)))],
                ..Default::default()
            });
        };
        clear(
            &mut encoder,
            &exposure.direct,
            Color {
                r: 0.25,
                a: mapped,
                ..Color::TRANSPARENT
            },
        );
        clear(
            &mut encoder,
            &exposure.ambient,
            Color {
                g: 0.25,
                ..Color::TRANSPARENT
            },
        );
        developer.record_with(
            (&d, &mut encoder),
            camera.clone(),
            mode,
            &exposure,
            &output.create_view(&Default::default()),
            |encoder| {
                let shares = Color {
                    r: 0.6,
                    g: sky,
                    b: sun,
                    a: 0.,
                };
                clear(encoder, &exposure.share, shares);
            },
        );
        q.submit([encoder.finish()]);
        read(&d, &q, &output)[(0, 0)]
    };

    // The screen sees about half the sky (0.6 ^ 1.35) and the shadow map
    // sees half the sun. Either grid estimate can add shade beyond that.
    let local = pixel(0.5, 0., 0.);
    assert_eq!(local, pixel(0.5, 0.4, 0.4));
    assert!(pixel(0.5, 0.8, 0.)[1] < local[1]);
    assert!(pixel(0.5, 0., 0.8)[0] < local[0]);
    // A zero in the direct alpha channel protects unlit colour.
    assert_eq!(pixel(0., 0., 1.), pixel(0., 0., 0.));
}

/// A perspective scene lights many placements from one grid. Reference lighting
/// ignores the effects and releases the grid without losing the choices.
#[test]
#[ignore = "requires a GPU"]
fn lighting_follows_the_ecotope_view() {
    let mut shoot = Shoot::new("tg_oak_woodland");
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let mut view = View {
        zoom: 2.,
        ..Default::default()
    };
    let mut draw = |view, name| {
        let (picture, _) = shoot.draw([800, 600], view, None, Content::Models);
        if let Some(folder) = &folder {
            picture
                .save(folder.join(format!("woodland_{name}.png")))
                .unwrap();
        }
        (picture, shoot.viewer.report().1.extra)
    };
    let (plain, base) = draw(view, "plain");
    view.scene.sky_occlusion = true;
    view.scene.voxel_shadows = true;
    let (lit, with_grid) = draw(view, "both");
    assert!(with_grid > base);
    let (_, reference) = draw(
        View {
            mode: crate::preview::Mode::Reference,
            ..view
        },
        "reference",
    );
    assert_eq!(reference, base);
    view.scene = LodletsView::default();
    let (again, _) = draw(view, "restored");
    assert!(covered(&lit, &plain).len() > covered(&again, &plain).len());
}

/// Trees must not visibly change colour where voxels take over from triangles.
#[test]
#[ignore = "requires a GPU"]
fn voxels_have_the_colours_of_triangles() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let names = std::env::var("PROCGENA_SCENES").unwrap_or("tg_oak_woodland".into());
    for name in names.split_whitespace() {
        let mut shoot = Shoot::new(name);
        let size = [960, 720];

        // Leaves and twigs are voxels in the closer view, while trunks are still
        // triangles. In the other, voxels have just replaced whole plants.
        for (label, zoom) in [("parts", 1.), ("whole", 0.25)] {
            let view = View {
                zoom,
                ..Default::default()
            };
            let (empty, _) = shoot.draw(size, view, None, Content::Nothing);
            let [(mesh, all, _), (auto, triangles, voxels)] =
                [HandoffMode::Mesh, HandoffMode::Auto].map(|mode| {
                    shoot.viewer.mode = mode;
                    let (picture, _) = shoot.draw(size, view, None, Content::Models);
                    if let Some(folder) = &folder {
                        let path = folder.join(format!("{name}_{label}_{mode:?}.png"));
                        picture.save(path).unwrap();
                    }
                    let drawn = shoot.viewer.drawn().unwrap();
                    (picture, drawn.meshlets.triangles, drawn.voxels[0])
                });

            // From afar, only stones and the like are still triangles.
            assert!(voxels > 0, "{name}, {label}: no voxels");
            let trunks = triangles > all / 50;
            assert_eq!(trunks, label == "parts", "{name}: {triangles} of {all}");

            let [triangles, voxels] = colours([&mesh, &auto], &empty);
            let share = voxels / triangles;
            eprintln!("{name}: {triangles:.3} as triangles, {label} {share:.2} of that");
            assert!(
                (share - 1.).abs().max_element() < 0.19,
                "{name}, {label}: {share}"
            );
        }
    }
}

/// Set `PROCGENA_SCENE_IMAGES` to a folder to save the pictures, and
/// `PROCGENA_SCENES` to a list of Ecotopes to draw those instead.
#[test]
#[ignore = "requires a GPU"]
fn ecotopes_are_drawn_with_models() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let names = std::env::var("PROCGENA_SCENES").unwrap_or("tg_oak_woodland".into());
    for name in names.split_whitespace() {
        let mut shoot = Shoot::new(name);
        let save = |label: &str, picture: &RgbaImage| {
            if let Some(folder) = &folder {
                let path = folder.join(format!("{name}_{label}.png"));
                picture.save(path).unwrap();
            }
        };
        let size = [1280, 960];
        let whole = View {
            pitch: 0.3,
            ..Default::default()
        };
        let far = View {
            zoom: 0.25,
            ..whole
        };
        let near = View { zoom: 4., ..whole };

        for (label, view) in [("near", near), ("whole", whole), ("far", far)] {
            let (empty, _) = shoot.draw(size, view, None, Content::Nothing);
            let (meshes, _) = shoot.draw(size, view, None, Content::Meshes);
            save(&format!("{label}_meshes"), &meshes);
            for (preset, quality) in PRESETS {
                let mut view = view;
                view.scene.quality = quality;
                let (picture, _) = shoot.draw(size, view, None, Content::Models);
                save(&format!("{label}_{preset}"), &picture);

                // Models fill about the same part of the view as meshes.
                let [own, theirs] = [&picture, &meshes].map(|p| covered(p, &empty).len() as f32);
                let share = own / theirs;
                eprintln!("{name} {label} {preset}: fills {share:.2} of what meshes do");
                assert!(
                    (share - 1.).abs() < 0.15,
                    "{name} {label} {preset}: {share}"
                );
            }
            let mut view = view;
            view.scene.paint = true;
            let (levels, _) = shoot.draw(size, view, None, Content::Models);
            save(&format!("{label}_levels"), &levels);
        }

        // Some clicks on what the picture shows land on models.
        let modelled: BTreeSet<u32> = shoot
            .scene
            .objects(None)
            .iter()
            .map(|o| o.pick_id)
            .collect();
        let size = [320, 240];
        let (empty, _) = shoot.draw(size, whole, None, Content::Nothing);
        let (picture, _) = shoot.draw(size, whole, None, Content::Models);
        let shown = covered(&picture, &empty);
        let hits = (1..8).filter(|&i| {
            let [x, y] = shown[i * shown.len() / 8];
            let at = [(x as f32 + 0.5) / 320., (y as f32 + 0.5) / 240.];
            let (_, id) = shoot.draw(size, whole, Some(at), Content::Models);
            modelled.contains(&id.unwrap())
        });
        assert!(hits.count() > 0, "{name}: no click hits a model");
    }
}

/// Set `PROCGENA_BAKES` to a list such as `flora/tg_apple_tree stone/ore` to
/// time those recipes instead.
#[test]
#[ignore = "requires a GPU"]
fn specimens_bake_into_models() {
    let (d, q) = device();
    let (generator, mut maps) = (Generator::new(&d), Maps::default());
    let names = std::env::var("PROCGENA_BAKES")
        .unwrap_or("flora/tg_english_oak flora/tg_salal stone/boulder".into());
    for name in names.split_whitespace() {
        let (kind, key) = name.split_once('/').unwrap();
        let layer = procgena_core::library::Layer::BuiltIn;
        let library = maps.library().clone();
        let spec = Specimen::resolve(&library, kind, key, layer).unwrap();
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = grow(&generator, &d, &mut encoder, &viewed(&spec), &library).unwrap();
        q.submit([encoder.finish()]);
        let textures = Textures::new(&mut maps, &d, &q, &mesh.materials);
        maps.check_paint().unwrap();

        let start = Instant::now();
        let mesh = (spec.kind, &mesh);
        let baked = bake((&d, &q), mesh, &textures, [7; 16]).unwrap();
        let model = baked.file;
        let light = baked.light.expect("densities for the whole specimen");
        assert_eq!(light.fields().len(), 3);
        assert!(!light.fields()[0].samples().is_empty());
        let scene = &model.layout().scene;
        let all: Vec<usize> = (0..scene.materials.len()).collect();
        let numbers = kinds(model.layout(), &all);
        eprintln!("{name}: {:?}, materials {numbers:?}", start.elapsed());
        for (part, voxels) in model.layout().parts.iter().zip(model.voxels()) {
            let copies = part.placements.iter().map(|&p| &scene.placements[p]);
            let triangles = copies.map(|p| u64::from(scene.surfaces[p.surface].triangles));
            let triangles: u64 = triangles.sum();
            eprintln!(
                "  {:?}: {} placements, {triangles} triangles, voxels {}",
                part.part_name.as_ref().or(part.set.as_ref()).unwrap(),
                part.placements.len(),
                voxels.is_some(),
            );
            assert_eq!(voxels.is_some(), part.policy.lod.own.voxlets(), "{name}");
        }
        let start = Instant::now();
        let file = model.to_bytes().unwrap();
        eprintln!("  saved: {} MB in {:?}", file.len() >> 20, start.elapsed());
        let saved = ModelFile::from_bytes(&file).unwrap();
        assert_eq!(saved.recipe(), &model.layout().recipe, "{name}");
        assert!(saved.recipe().parts.contains_key("Solid"), "{name}");
    }
}

/// Draws one plant as Studio's viewer does, with and without its model.
struct Pot {
    gpu: (Device, Queue),
    stage: Stage,
    viewer: Viewer,
    mesh: GpuMesh,
    model: Arc<Model>,
    frame: Frame<'static>,
}

impl Pot {
    /// Grows the built-in plant `key` at full detail, and waits for its model.
    fn new(key: &str) -> Self {
        let layer = procgena_core::library::Layer::BuiltIn;
        let pot = Self::of(key, |library| {
            Specimen::resolve(library, "flora", key, layer).unwrap()
        });
        assert!(!pot.mesh.materials.cards, "{key} has cards");
        pot
    }

    /// Does the same for the specimen that `find` returns from the library. `key` is only a
    /// name for it.
    fn of(key: &str, find: impl FnOnce(&procgena_core::library::Library) -> Specimen) -> Self {
        let (d, q) = device();
        let generator = Arc::new(Generator::new(&d));
        let stage = Stage::new(&d);
        let mut viewer = Viewer::new(&d, &q, generator.clone());
        let library = stage.maps.library().clone();
        let spec = find(&library);

        let mut encoder = d.create_command_encoder(&Default::default());
        let host = Default::default();
        let grown = grow_to_show(
            (&d, &q),
            &generator,
            &mut encoder,
            &spec,
            host,
            &library,
            None,
        );
        let mesh = grown.unwrap().shown;
        let (tx, rx) = channel();
        mesh.measure(&d, &mut encoder, move |own| tx.send(own).unwrap());
        q.submit([encoder.finish()]);
        d.poll(PollType::wait_indefinitely()).unwrap();
        let frame = Frame::plant(&rx.recv().unwrap().unwrap());

        let start = Instant::now();
        let model = viewer.models.request(&library, &spec, &mesh.materials);
        let model = model.unwrap();
        while model.is_pending() {
            assert!(start.elapsed().as_secs() < 300, "{key}: too slow");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(model.error(), None, "{key}");
        eprintln!("{key}: model ready after {:?}", start.elapsed());
        Self {
            gpu: (d, q),
            stage,
            viewer,
            mesh,
            model,
            frame,
        }
    }

    /// Draws the plant's mesh, or its model if the view asks for one.
    fn draw(&mut self, view: View) -> RgbaImage {
        let (d, q) = &self.gpu;
        let size = [960, 960];
        let output = crate::preview::tests::readable_output(d, size);
        let texture = output.create_view(&Default::default());
        self.viewer.resize(d, size);
        self.viewer.refresh();
        self.viewer.show(&[Placed {
            model: self.model.clone(),
            pick_id: 0,
            copy: 0,
            transform: Mat4::IDENTITY,
        }]);
        for _ in 0..2000 {
            let mut encoder = d.create_command_encoder(&Default::default());
            let (stage, mesh) = (&mut self.stage, &self.mesh);
            if view.plant.is_some() {
                let viewer = &mut self.viewer;
                let gpu = (d, q);
                let frame = self.frame;
                let drawn =
                    stage.draw_plant(gpu, &mut encoder, mesh, viewer, &texture, view, None, frame);
                drawn.unwrap();
            } else {
                let target = Target::new(d, size);
                stage.draw(q, d, &mut encoder, mesh, &target, &texture, view, None);
            }
            q.submit([encoder.finish()]);
            d.poll(PollType::wait_indefinitely()).unwrap();
            let (loaded, error) = stage.maps.poll(d, q);
            assert_eq!(error, None);
            let waits = loaded || stage.maps.waiting();
            if !waits && (view.plant.is_none() || self.viewer.settled()) {
                return read(d, q, &output);
            }
        }
        panic!("the picture never settles");
    }

    /// The view without the plant, but with the same frame.
    fn draw_empty(&mut self, view: View) -> RgbaImage {
        let mesh = &mut self.mesh;
        let count = std::mem::take(&mut mesh.vertex_count);
        let kept = (mesh.indirect.take(), mesh.sprigs.take());
        let picture = self.draw(View {
            plant: None,
            ..view
        });
        self.mesh.vertex_count = count;
        (self.mesh.indirect, self.mesh.sprigs) = kept;
        picture
    }
}

/// The left, top, right and bottom edge of these pixels.
fn edges(pixels: &[[u32; 2]]) -> [u32; 4] {
    let along = |axis: usize| pixels.iter().map(move |at| at[axis]);
    let low = |axis| along(axis).min().unwrap();
    let high = |axis| along(axis).max().unwrap();
    [low(0), low(1), high(0), high(1)]
}

/// The mean position of these pixels, then their standard deviation from it,
/// across and down.
fn extent(pixels: &[[u32; 2]]) -> [f32; 4] {
    let mean = |values: &dyn Fn(&[u32; 2]) -> f32| {
        pixels.iter().map(|at| f64::from(values(at))).sum::<f64>() as f32 / pixels.len() as f32
    };
    let [x, y] = [0, 1].map(|axis| mean(&|at| at[axis] as f32));
    let [wide, tall] = [(0, x), (1, y)]
        .map(|(axis, middle)| mean(&|at| (at[axis] as f32 - middle).powi(2)).sqrt());
    [x, y, wide, tall]
}

#[test]
fn a_plant_that_cannot_grow_is_not_building() {
    use crate::preview::{PlantStatus, Preview};
    let preview = Preview::new(&mut Default::default(), &mut Default::default());
    let layer = procgena_core::library::Layer::BuiltIn;
    let spec = Specimen::resolve(&preview.library, "flora", "tg_salal", layer).unwrap();
    preview.pretend(&spec, false, Some(PlantStatus::Building));
    preview.feedback.lock().unwrap().baking = 1;

    let subject = preview.subject(&spec);
    preview.feedback.lock().unwrap().fail(subject, "too tall");
    assert_eq!(
        preview.plant_status(),
        Some(PlantStatus::Failed("too tall".into()))
    );
    assert_eq!(preview.feedback.lock().unwrap().baking, 0);
}

/// Set `PROCGENA_SCENE_IMAGES` to a folder to save the pictures, and
/// `PROCGENA_PLANTS` to a list of plants to draw those instead.
#[test]
#[ignore = "requires a GPU"]
fn a_plant_is_drawn_alone_with_its_model() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    // A tree and a shrub with sprigs, and a fern whose leaves are always modelled.
    let names = "tg_english_oak_full tg_salal tg_western_sword_fern";
    let names = std::env::var("PROCGENA_PLANTS").unwrap_or(names.into());
    for name in names.split_whitespace() {
        let mut pot = Pot::new(name);
        let save = |label: &str, picture: &RgbaImage| {
            if let Some(folder) = &folder {
                picture
                    .save(folder.join(format!("{name}_{label}.png")))
                    .unwrap();
            }
        };
        let view = |quality, distance| View {
            pan: [0.1, -0.05],
            plant: Some(LodletsView {
                quality,
                distance,
                ..Default::default()
            }),
            ..Default::default()
        };
        let max = view(ViewQuality::MAX, None);
        let empty = pot.draw_empty(max);
        let usual = pot.draw(View { plant: None, ..max });
        save("normal", &usual);

        // The model takes up the same part of the picture as the mesh, whatever
        // the quality and the distance.
        let mut check = |label: &str, view: View| {
            let picture = pot.draw(view);
            save(label, &picture);
            let [own, theirs] = [&picture, &usual].map(|picture| covered(picture, &empty));
            let share = own.len() as f32 / theirs.len() as f32;
            let drawn = pot.viewer.drawn().unwrap();
            let work = (drawn.meshlets.triangles, drawn.voxels[0]);
            eprintln!("{name} {label}: {work:?}, fills {share:.2} of what the mesh does");
            assert!((share - 1.).abs() < 0.2, "{name} {label}: {share}");
            let [own, theirs] = [own, theirs].map(|pixels| edges(&pixels));
            for (own, theirs) in own.into_iter().zip(theirs) {
                assert!(own.abs_diff(theirs) < 40, "{name} {label}: {own} {theirs}");
            }
            (picture, work)
        };
        let (near, (all, _)) = check("Max", max);
        let (_, (many, _)) = check("High", view(ViewQuality::HIGH, None));
        let (_, (some, _)) = check("Medium", view(ViewQuality::MEDIUM, None));
        let (_, (few, _)) = check("Low", view(ViewQuality::LOW, None));
        assert!(
            few <= some && some <= many && many <= all,
            "{name}: {all}, {many}, {some}, {few}"
        );
        let painted = LodletsView {
            paint: true,
            ..max.plant.unwrap()
        };
        let (levels, _) = check(
            "levels",
            View {
                plant: Some(painted),
                ..max
            },
        );
        assert_ne!(levels, near, "{name}: the levels have no colours");

        // The distance of the view itself changes nothing. A larger one leaves
        // fewer triangles, until only voxels are left. The camera stays put.
        let Frame::Plant { size, .. } = pot.frame else {
            unreachable!()
        };
        let own = crate::preview::distance(max, size);
        let mut last = u64::MAX;
        for times in [0.0625, 1., 4., 16., 64.] {
            let label = format!("from_{:.1}m", own * times);
            let far = view(ViewQuality::MAX, Some(own * times));
            let picture = pot.draw(far);
            save(&label, &picture);
            let drawn = pot.viewer.drawn().unwrap();
            let triangles = drawn.meshlets.triangles;
            eprintln!(
                "{name} {label}: {triangles} triangles, {:?} voxel parts",
                drawn.voxels
            );
            // Large cubes lose the thin tips of leaves, so compare whole shapes.
            // They can also move these by up to half a cube.
            let most = 15_f32.max(ViewQuality::MAX.voxel_size * times / 2.);
            let [here, there] = [&picture, &near].map(|picture| extent(&covered(picture, &empty)));
            eprintln!("  middle and spread {here:.1?}, usually {there:.1?}");
            for (here, there) in here.into_iter().zip(there) {
                assert!(
                    (here - there).abs() < most,
                    "{name} {label}: {here} {there}"
                );
            }
            if times == 1. {
                assert_eq!(triangles, all, "{name}");
            }
            assert!(
                triangles < last || last == 0,
                "{name}: {triangles} of {last}"
            );
            assert!(
                triangles > 0 || times >= 1.,
                "{name}: no triangles up close"
            );
            last = triangles;
        }
        assert_eq!(last, 0, "{name}: triangles from far away");
    }
}

/// A plant or piece of dead wood that [`portraits`] draws.
#[derive(serde::Deserialize)]
struct Portrait {
    name: String,
    /// The recipe to draw, such as `flora/tg_salal`, or nothing for a TreeGen plant that
    /// `settings` describes in full.
    #[serde(default)]
    recipe: String,
    /// Settings that replace those of the recipe.
    #[serde(default)]
    settings: serde_json::Value,
    /// Width of the close-up in metres.
    #[serde(default = "Portrait::usual_width")]
    width: f32,
}

impl Portrait {
    fn usual_width() -> f32 {
        0.5
    }

    fn specimen(&self, library: &procgena_core::library::Library) -> Specimen {
        let name = &self.name;
        let Some((kind, key)) = self.recipe.split_once('/') else {
            let plant = procgena_flora::import_treegen(&self.settings.to_string());
            let plant = plant.unwrap_or_else(|error| panic!("{name}: {error}"));
            let mut spec = Specimen::resolve(
                library,
                "flora",
                "tg_salal",
                procgena_core::library::Layer::BuiltIn,
            )
            .unwrap();
            spec.value = Arc::new(serde_json::to_value(&plant.options).unwrap());
            return spec;
        };
        let layer = procgena_core::library::Layer::BuiltIn;
        let mut spec = Specimen::resolve(library, kind, key, layer).unwrap();
        fn merge(value: &mut serde_json::Value, changes: &serde_json::Value) {
            match changes.as_object() {
                Some(changes) => {
                    for (key, change) in changes {
                        merge(&mut value[key], change);
                    }
                }
                None if changes.is_null() => {}
                None => *value = changes.clone(),
            }
        }
        merge(Arc::make_mut(&mut spec.value), &self.settings);
        spec
    }
}

/// Draws plants and dead wood from the same places every time, to compare two versions of
/// Studio. Each gets a picture of the whole and a close-up of its leaves, both also in neutral
/// light, and the same whole with the detail that LODlets gives it from 4 and 16 times as far
/// away.
///
/// Set `PROCGENA_PORTRAITS` to a folder with a `portraits.json`, a list of [`Portrait`]s, or
/// the test does nothing. `cameras.json` there keeps where each was seen from. Delete it to aim
/// again. The pictures and their triangle counts go to the folder `PROCGENA_PORTRAITS_OUT`.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn portraits() {
    use std::collections::BTreeMap;
    let Some(folder) = std::env::var_os("PROCGENA_PORTRAITS").map(PathBuf::from) else {
        return;
    };
    let out = PathBuf::from(std::env::var_os("PROCGENA_PORTRAITS_OUT").unwrap());
    let read = |name: &str| std::fs::read_to_string(folder.join(name));
    let wanted: Vec<Portrait> = serde_json::from_str(&read("portraits.json").unwrap()).unwrap();
    // The middle and width in metres of the whole view, then of the close-up.
    let mut cameras: BTreeMap<String, [[f32; 4]; 2]> = read("cameras.json").map_or_else(
        |_| Default::default(),
        |s| serde_json::from_str(&s).unwrap(),
    );
    let only = std::env::var("PROCGENA_PORTRAITS_ONLY").unwrap_or_default();
    let mut counts = String::new();

    for portrait in wanted.iter().filter(|p| p.name.contains(&only)) {
        let name = &portrait.name;
        let mut pot = Pot::of(name, |library| portrait.specimen(library));
        let (d, q) = &pot.gpu;
        let (vertices, sprigs) = pot.mesh.read_parts(d, q).unwrap();
        let (middle, extent) = match pot.frame {
            Frame::Plant { centre, size } => (centre, size),
            _ => unreachable!(),
        };
        let usual = View {
            grid: false,
            ..Default::default()
        };

        // Aim the close-up at the leaf nearest the camera.
        let eye = usual.axes()[2];
        let own = vertices.iter().filter(|v| v.material == super::model::LEAF);
        let own = own.map(|v| Vec3::from(v.position));
        let placed = sprigs.iter().flat_map(|s| &s.placements);
        let nearest = own
            .chain(placed.map(|p| Vec3::from(p.position)))
            .max_by(|a, b| a.dot(eye).total_cmp(&b.dot(eye)))
            .unwrap_or(middle);
        let [whole, close] = *cameras.entry(name.clone()).or_insert([
            middle.extend(1.44 * extent).to_array(),
            nearest.extend(portrait.width).to_array(),
        ]);
        let aim = |[x, y, z, width]: [f32; 4]| {
            let mut view = View {
                zoom: 1.44 * extent / width,
                ..usual
            };
            view.centre_on((Vec3::new(x, y, z) - middle) / extent);
            view
        };

        // Draw the mesh, then its model.
        let save = |label: &str, picture: &RgbaImage| {
            let path = out.join(format!("{name}_{label}.png"));
            picture.save(path).unwrap();
        };
        save("whole", &pot.draw(aim(whole)));
        save("close", &pot.draw(aim(close)));
        for (label, camera) in [("neutral", whole), ("neutral_close", close)] {
            let view = View {
                mode: crate::preview::Mode::Reference,
                ..aim(camera)
            };
            save(label, &pot.draw(view));
        }
        for times in [1., 4., 16.] {
            let view = View {
                plant: Some(LodletsView {
                    quality: ViewQuality::HIGH,
                    distance: Some(times * 1.5 * whole[3]),
                    ..Default::default()
                }),
                ..aim(whole)
            };
            save(&format!("lod{times}"), &pot.draw(view));
        }

        let copies = sprigs
            .iter()
            .map(|s| s.vertices.len() / 3 * s.placements.len());
        let triangles = vertices.len() / 3 + copies.sum::<usize>();
        let cards = pot.mesh.materials.cards || pot.mesh.materials.cutoff > 0.;
        counts += &format!("{name}\t{triangles}\t{cards}\n");
        eprintln!("{name}: {triangles} triangles, cards {cards}");
        std::fs::write(out.join("counts.tsv"), &counts).unwrap();
    }
    let cameras = serde_json::to_string_pretty(&cameras).unwrap();
    std::fs::write(folder.join("cameras.json"), cameras).unwrap();
}
