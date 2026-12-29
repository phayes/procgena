//! Changing a plant's settings while it is on screen.
use super::super::{Preview, Renderer, repaint::QUIET};
use super::*;
use bevy::render::{render_asset::RenderAssets, texture::GpuImage};
use procgena_gpu::Materials;
use std::sync::Arc;
use std::time::Instant;

/// Studio's main picture of one plant.
struct Screen {
    device: Device,
    queue: Queue,
    renderer: Renderer,
    preview: Preview,
    images: RenderAssets<GpuImage>,
}

impl Screen {
    fn new(key: &str) -> Self {
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
        preview.main.specimen = flora(key);

        let texture_descriptor = TextureDescriptor {
            label: None,
            size: Extent3d {
                width: 512,
                height: 512,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[][..],
            texture_binding_view_dimension: None,
        };
        let texture = device.create_texture(&texture_descriptor);
        let image = GpuImage {
            texture_view: texture.create_view(&Default::default()).into(),
            texture: texture.into(),
            sampler: device.create_sampler(&Default::default()).into(),
            texture_descriptor,
            texture_view_descriptor: None,
            had_data: false,
        };
        let mut images = RenderAssets::default();
        images.insert(preview.main.handle.id(), image);
        Self {
            renderer: Renderer::new(&device, &queue),
            device,
            queue,
            preview,
            images,
        }
    }

    /// Draws a frame, and waits for the GPU. Returns the milliseconds it took.
    fn frame(&mut self) -> f64 {
        let start = Instant::now();
        self.renderer
            .draw(&self.preview, &self.images, &self.device, &self.queue)
            .unwrap();
        while !self.device.poll(PollType::Poll).unwrap().is_queue_empty() {}
        start.elapsed().as_secs_f64() * 1e3
    }

    fn set(&mut self, setting: &str, value: impl Into<serde_json::Value>) {
        let spec = &mut self.preview.main.specimen;
        Arc::make_mut(&mut spec.value)["recipe"][setting] = value.into();
    }

    /// The textures that the plant on screen wears.
    fn worn(&self) -> Materials {
        self.renderer.mesh.as_ref().unwrap().1.materials.clone()
    }

    /// The textures of the plant with its current settings.
    fn own(&self) -> Materials {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let library = self.renderer.stage.maps.library();
        let spec = super::super::viewed(&self.preview.main.specimen);
        let mut materials = super::super::grow(
            &self.renderer.generator,
            &self.device,
            &mut encoder,
            &spec,
            library,
        )
        .unwrap()
        .materials;
        super::super::maps::use_swatch(&mut materials);
        materials
    }
}

#[test]
#[ignore = "requires a GPU"]
fn textures_wait_until_the_settings_rest() {
    let mut screen = Screen::new("tg_new_england_aster");
    screen.frame();
    let first = screen.worn();
    let height = screen.preview.main.specimen.value["recipe"]["height"]
        .as_f64()
        .unwrap();

    // Each step of a slider grows the plant, in the textures it had before.
    for step in 1..=5 {
        screen.set("height", height * (1. + 0.02 * f64::from(step)));
        screen.frame();
        let worn = screen.worn();
        assert_eq!(worn.leaf, first.leaf, "step {step}");
        assert_ne!(worn.leaf, screen.own().leaf, "step {step}");
    }

    // Then its own textures are painted, one in each frame.
    std::thread::sleep(QUIET);
    for _ in 0..3 {
        screen.frame();
    }
    assert!(screen.renderer.repaint.is_none());
    let (worn, own) = (screen.worn(), screen.own());
    assert_eq!((worn.leaf, worn.surface), (own.leaf, own.surface));
}

#[test]
#[ignore = "requires a GPU"]
fn a_plant_wears_its_own_textures_at_once_if_they_look_the_same() {
    let mut screen = Screen::new("tg_english_oak_full");
    screen.frame();
    let gnarl = &screen.preview.main.specimen.value["recipe"]["trunkNoise"];
    let gnarl = gnarl.as_f64().unwrap();
    screen.set("trunkNoise", gnarl + 0.01);
    screen.frame();
    assert!(screen.renderer.repaint.is_none());
    assert_eq!(screen.worn().surface, screen.own().surface);
}

#[test]
#[ignore = "requires a GPU"]
fn a_field_plant_keeps_its_texture_while_only_its_shape_changes() {
    let mut screen = Screen::new("tg_new_england_aster");
    screen.frame();
    let leaf = screen.worn().leaf.unwrap();
    assert!(leaf.starts_with("flora/swatch/"), "{leaf}");
    let density = &screen.preview.main.specimen.value["recipe"]["density"];
    let density = density.as_f64().unwrap();
    screen.set("density", density * 0.9);
    screen.frame();
    assert!(screen.renderer.repaint.is_none());
    assert_eq!(screen.worn().leaf, screen.own().leaf);
}

#[test]
#[ignore = "requires a GPU"]
fn twigs_and_leaves_are_kept_until_a_setting_changes_them() {
    let mut screen = Screen::new("tg_english_oak_full");
    let leaves = |screen: &mut Screen| {
        screen.frame();
        let mesh = &screen.renderer.mesh.as_ref().unwrap().1;
        mesh.sprigs.as_ref().unwrap().vertices.clone()
    };
    let first = leaves(&mut screen);
    screen.set("trunkNoise", 0.1);
    assert_eq!(leaves(&mut screen), first);
    screen.set("leafCurl", 0.3);
    assert_ne!(leaves(&mut screen), first);
}

/// Prints how long each step of a slider takes, for one that changes the leaves of a tree and
/// one that doesn't. `PROCGENA_FLORA_KEYS` lists the recipes to try, separated by commas.
#[test]
#[ignore = "a benchmark"]
fn time_slider_steps() {
    let keys = std::env::var("PROCGENA_FLORA_KEYS")
        .unwrap_or("tg_english_oak_full,tg_new_england_aster,tg_pampas_grass".into());
    for key in keys.split(',') {
        let mut screen = Screen::new(key);
        let first = screen.frame();
        let mut time = |setting: &str| {
            let start = screen.preview.main.specimen.value["recipe"][setting]
                .as_f64()
                .unwrap();
            let mut steps: Vec<f64> = (1..=12)
                .map(|step| {
                    screen.set(setting, start * (1. - 0.01 * f64::from(step)));
                    screen.frame()
                })
                .collect();
            steps.sort_by(f64::total_cmp);
            steps[6]
        };
        let (height, flare) = (time("height"), time("flare"));
        std::thread::sleep(QUIET);
        let rest: Vec<_> = (0..3).map(|_| screen.frame().round()).collect();
        println!(
            "{key}: first {first:.0} ms, height {height:.0} ms, flare {flare:.0} ms, \
             at rest {rest:?}"
        );
    }
}
