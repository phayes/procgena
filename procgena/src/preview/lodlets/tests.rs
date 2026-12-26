use super::{
    Viewer,
    model::{Textures, bake, kinds},
};
use crate::preview::{
    Subject,
    ecotope::{Prepared, Scene, Upload},
    grow,
    maps::Maps,
    render::{Frame, Pick, Quality, Stage, View},
    viewed,
};
use crate::recipes::{self, ECOTOPE};
use ::lodlets::draw::HandoffMode;
use futures_lite::future::block_on;
use glam::Vec3;
use image::RgbaImage;
use procgena_gpu::{Generator, Specimen};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, mpsc::channel},
    time::{Duration, Instant},
};
use wgpu::*;

/// A device with everything the adapter offers, such as ray tracing for faster
/// bakes, as Bevy gives Studio.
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
            for quality in [Quality::High, Quality::Medium, Quality::Low] {
                let view = View { quality, ..view };
                let (picture, _) = shoot.draw(size, view, None, Content::Models);
                save(&format!("{label}_{quality:?}"), &picture);

                // Models fill about the same part of the view as meshes.
                let [own, theirs] = [&picture, &meshes].map(|p| covered(p, &empty).len() as f32);
                let share = own / theirs;
                eprintln!("{name} {label} {quality:?}: fills {share:.2} of what meshes do");
                assert!(
                    (share - 1.).abs() < 0.15,
                    "{name} {label} {quality:?}: {share}"
                );
            }
            let view = View {
                paint: true,
                ..view
            };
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
    let baker = ::lodlets::ModelBaker::new(&d, &q).unwrap();
    eprintln!("ray tracing: {}", baker.uses_ray_tracing());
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
        let model = bake(&baker, (&d, &q), mesh, &textures).unwrap();
        let scene = &model.layout.scene;
        let all: Vec<usize> = (0..scene.materials.len()).collect();
        let numbers = kinds(&model.layout, &all);
        eprintln!("{name}: {:?}, materials {numbers:?}", start.elapsed());
        for (part, voxels) in model.layout.parts.iter().zip(&model.voxels) {
            let copies = part.placements.iter().map(|&p| &scene.placements[p]);
            let triangles = copies.map(|p| u64::from(scene.surfaces[p.surface].triangles));
            let triangles: u64 = triangles.sum();
            eprintln!(
                "  {:?}: {} placements, {triangles} triangles, voxels {}",
                part.tag.as_ref().or(part.set.as_ref()).unwrap(),
                part.placements.len(),
                voxels.is_some(),
            );
            assert_eq!(voxels.is_some(), part.policy.lod.own.voxlets(), "{name}");
        }
        let start = Instant::now();
        let file = baker.read(&model, [0; 16]).unwrap().to_bytes().unwrap();
        eprintln!("  saved: {} MB in {:?}", file.len() >> 20, start.elapsed());
    }
}
