use super::*;
use crate::preview::PreviewPlugin;
use crate::studio::editor;
use bevy::prelude::On;
use bevy::{
    app::PluginsState,
    camera::RenderTarget,
    core_pipeline::tonemapping::Tonemapping,
    prelude::{App, AssetPlugin, Assets, Camera2d, Entity, Image as Picture, PluginGroup, With},
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        pipelined_rendering::PipelinedRenderingPlugin,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::{ExitCondition, WindowPlugin},
    winit::WinitPlugin,
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use image::RgbaImage;
use std::{
    path::PathBuf,
    sync::mpsc::channel,
    time::{Duration, Instant},
};

/// Studio's interface without its preview, which reports what a test tells it.
pub(in crate::studio::ui) struct Bench {
    pub editor: Editor,
    ctx: Context,
    pub preview: Preview,
    /// The size of the window.
    pub window: Vec2,
}

impl Bench {
    /// Opens the built-in plant `key`, and lays everything out.
    pub fn new(key: &str) -> Self {
        let ctx = Context::default();
        theme(&ctx);
        let mut own = Self {
            editor: Editor::new(Library::open(None)),
            ctx,
            preview: Preview::new(&mut Default::default(), &mut Default::default()),
            window: vec2(1440., 900.),
        };
        own.open("flora", key);
        own.frame(vec![]);
        own
    }

    pub fn open(&mut self, kind: &str, key: &str) {
        let id = self.editor.library.find(kind, key, true).unwrap();
        self.editor.select(id);
    }

    /// Reports the plant on screen as grown, with or without cards.
    pub fn grown(&self, cards: bool, status: Option<PlantStatus>) {
        let shown = self.editor.displayed();
        self.preview.pretend(shown, cards, status);
    }

    /// Runs a few frames, the first with these events. Returns every text on
    /// screen and its middle.
    pub fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let mut events = Some(events);
        let mut texts = vec![];
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.window)),
                events: events.take().unwrap_or_default(),
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |_| {
                self.editor.visible.clear();
                self.editor.show(&self.ctx, &self.preview);
            });
            output.textures_delta.clear();
            let shapes = output.shapes.into_iter();
            texts = shapes
                .filter_map(|own| match &own.shape {
                    Shape::Text(text) => Some((
                        text.galley.text().to_owned(),
                        text.visual_bounding_rect().center(),
                    )),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    pub fn shows(&mut self, text: &str) -> bool {
        self.frame(vec![]).iter().any(|(own, _)| own == text)
    }

    pub fn find(&mut self, text: &str) -> Pos2 {
        let texts = self.frame(vec![]);
        let found = texts.iter().find(|(own, _)| own == text);
        found.unwrap_or_else(|| panic!("no {text} in {texts:?}")).1
    }

    pub fn click_at(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            let click = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos), click]);
        }
    }

    pub fn click(&mut self, text: &str) {
        let pos = self.find(text);
        self.click_at(pos);
    }

    pub fn press(&mut self, key: Key) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn quality(&self) -> ViewQuality {
        self.editor.view.plant.expect("the menu is open").quality
    }
}

#[test]
fn the_menu_is_offered_only_for_plants_without_cards() {
    let mut bench = Bench::new("tg_english_oak_full");
    assert!(!bench.shows("LODlets"), "before the plant has grown");
    bench.grown(true, None);
    assert!(!bench.shows("LODlets"), "with cards");
    bench.grown(false, None);
    assert!(bench.shows("LODlets"), "without cards");
    assert_eq!(bench.editor.view.plant, None);

    // An edited plant keeps the button until it is known to have cards.
    let edited = bench.editor.library.current().current.seeded(704);
    bench.editor.library.selected().edit(edited, false);
    assert!(bench.shows("LODlets"), "while an edited plant grows");
    bench.grown(true, None);
    assert!(!bench.shows("LODlets"), "once it has cards");

    // So do stones and dead wood, but no other kinds.
    for (kind, key) in [("stone", "boulder"), ("deadwood", "mossy_log")] {
        bench.open(kind, key);
        bench.grown(false, None);
        assert!(bench.shows("LODlets"), "{kind}");
    }
    for (kind, key) in [("mushroom", "chanterelle"), ("vine", "english_ivy")] {
        bench.open(kind, key);
        assert!(!bench.shows("LODlets"), "{kind}");
    }
}

#[test]
fn stones_and_dead_wood_show_the_settings_that_change_them() {
    let mut bench = Bench::new("tg_english_oak_full");
    for (kind, key, cubes, fade) in [
        ("flora", "tg_english_oak_full", true, false),
        ("stone", "boulder", false, true),
        ("deadwood", "mossy_log", true, true),
    ] {
        bench.open(kind, key);
        bench.grown(false, Some(PlantStatus::Drawn));
        bench.frame(vec![]);
        if !bench.editor.lodlets.is_open() {
            bench.click("LODlets");
        }
        assert!(bench.editor.view.plant.is_some(), "{kind}");
        assert!(bench.shows("Triangle error"), "{kind}");
        assert_eq!(bench.shows("Cube size"), cubes, "{kind}");
        assert_eq!(bench.shows("Shadow cube size"), cubes, "{kind}");
        assert_eq!(bench.shows("Fade out at"), fade, "{kind}");
    }
}

/// Clicks through the whole menu of a scene that LODlets draws.
fn check_scene_menu(kind: &str, key: &str) {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.open(kind, key);
    bench.preview.pretend_scene(40., 3);
    let usual = bench.editor.view.scene;
    assert_eq!(usual, LodletsView::default());

    // The menu says how many models are on their way.
    bench.click("LODlets");
    assert!(bench.shows("Building 3 LODlets…"), "{kind}");
    bench.preview.pretend_scene(40., 0);
    assert!(bench.shows("Drawn with LODlets"), "{kind}");
    assert_eq!(bench.editor.view.plant, None, "{kind}");
    for setting in SETTINGS {
        assert!(bench.shows(setting.label), "{kind}: {}", setting.label);
    }

    // It takes the place of the list of qualities, and its settings stay when it
    // closes.
    assert!(!bench.shows("Quality"), "{kind}");
    bench.click("Low");
    bench.click("Show detail levels");
    bench.press(Key::Escape);
    assert!(!bench.shows("Drawn with LODlets"), "{kind}");
    let scene = bench.editor.view.scene;
    assert_eq!((scene.quality, scene.paint), (ViewQuality::LOW, true));

    // The button names them, and also tells of another viewing distance.
    bench.click("LODlets · Low");
    bench.click("Override viewing distance");
    assert_eq!(bench.editor.view.scene.distance, Some(40.), "{kind}");
    assert!(bench.shows("LODlets · Low · 40 m"), "{kind}");

    // Moving closer doesn't change the choice.
    bench.preview.pretend_scene(60., 0);
    bench.frame(vec![]);
    assert_eq!(bench.editor.view.scene.distance, Some(40.), "{kind}");

    // A plant has settings of its own, and starts with the menu closed.
    bench.open("flora", "tg_salal");
    bench.grown(false, Some(PlantStatus::Drawn));
    assert!(!bench.shows("Drawn with LODlets"), "{kind}");
    bench.click("LODlets");
    assert_eq!(bench.editor.view.plant, Some(LodletsView::default()));

    // The distance belongs to the scene it was chosen for.
    bench.open(kind, key);
    bench.frame(vec![]);
    assert!(!bench.shows("Drawn with LODlets"), "{kind}");
    let scene = bench.editor.view.scene;
    assert_eq!((scene.quality, scene.distance), (ViewQuality::LOW, None));
}

#[test]
fn an_ecotope_has_the_menu() {
    check_scene_menu("ecotope", "tg_coastal_forest");
}

#[test]
fn a_biome_has_the_menu_while_lodlets_draws_it() {
    check_scene_menu("biome", "tg_coastal_glade");

    // The other ways to draw its assets have no such settings.
    let mut bench = Bench::new("tg_english_oak_full");
    bench.open("biome", "tg_coastal_glade");
    bench.click("LODlets");
    bench.editor.view.asset_lod = crate::preview::AssetLod::Reduced;
    bench.frame(vec![]);
    assert!(!bench.editor.lodlets.is_open());
}

#[test]
fn the_menu_stays_open_until_its_button_or_escape_closes_it() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, None);

    // The usual view stays while the model is on its way.
    bench.click("LODlets");
    let max = LodletsView {
        quality: ViewQuality::MAX,
        distance: None,
        ..Default::default()
    };
    assert_eq!(bench.editor.view.plant, Some(max));
    bench.grown(false, Some(PlantStatus::Building));
    assert!(bench.shows("Building LODlet…"));
    bench.grown(false, Some(PlantStatus::Drawn));
    assert!(!bench.shows("Building LODlet…"));

    // Neither orbiting, zooming nor another menu closes it.
    let canvas = pos2(620., 700.);
    let yaw = bench.editor.view.yaw;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    bench.frame(vec![Event::PointerMoved(canvas), button(canvas, true)]);
    let there = canvas + vec2(60., 0.);
    bench.frame(vec![Event::PointerMoved(there)]);
    bench.frame(vec![button(there, false)]);
    assert_ne!(bench.editor.view.yaw, yaw);
    bench.click("Scene");
    assert!(bench.shows("Sun angle") && bench.shows("Drawn with LODlets"));

    // Escape closes one menu at a time.
    bench.press(Key::Escape);
    assert!(!bench.shows("Sun angle") && bench.shows("Drawn with LODlets"));
    bench.press(Key::Escape);
    assert!(!bench.shows("Drawn with LODlets"));
    assert_eq!(bench.editor.view.plant, None);

    // So does the button, and a plant with cards. Edits and other plants
    // without cards keep it open.
    bench.click("LODlets");
    assert!(bench.editor.view.plant.is_some());
    bench.click("LODlets");
    assert_eq!(bench.editor.view.plant, None);
    bench.click("LODlets");
    let edited = bench.editor.library.current().current.seeded(704);
    bench.editor.library.selected().edit(edited, false);
    bench.frame(vec![]);
    assert!(bench.editor.view.plant.is_some());
    bench.open("flora", "tg_salal");
    bench.grown(false, None);
    bench.frame(vec![]);
    assert!(bench.editor.view.plant.is_some());
    bench.open("flora", "tg_scots_pine");
    bench.grown(true, None);
    bench.frame(vec![]);
    assert_eq!(bench.editor.view.plant, None);
    assert!(!bench.shows("LODlets"));
}

#[test]
fn wires_and_parts_need_the_usual_view() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, None);
    bench.click("Wire");
    assert_eq!(bench.editor.view.mode, Mode::Wire);

    // They still work while the model is on its way. Once it is drawn, the
    // chosen one waits for the menu to close.
    bench.click("LODlets");
    let button = bench.find("LODlets");
    bench.grown(false, Some(PlantStatus::Building));
    bench.click("Parts");
    assert_eq!(bench.editor.view.mode, Mode::Parts);
    bench.grown(false, Some(PlantStatus::Drawn));
    bench.click("Wire");
    assert_eq!(bench.editor.view.mode, Mode::Parts);
    assert_eq!(bench.find("LODlets"), button, "the bar moved");
    bench.editor.view.focus = 1;
    bench.press(Key::I);
    assert!(!bench.editor.view.isolate);

    // Colouring the plant leaves Ecotopes and Biomes as they were.
    bench.click("Show detail levels");
    assert!(bench.editor.view.plant.unwrap().paint && !bench.editor.view.scene.paint);

    bench.press(Key::Escape);
    bench.click("Wire");
    assert_eq!(bench.editor.view.mode, Mode::Wire);
}

#[test]
fn every_asset_opens_lifelike_and_can_switch_to_even_light() {
    let mut bench = Bench::new("tg_english_oak_full");
    for (kind, key) in [
        ("flora", "tg_english_oak_full"),
        ("stone", "boulder"),
        ("ecotope", "oak_maple_forest"),
        ("biome", "plains"),
    ] {
        bench.open(kind, key);
        bench.frame(vec![]);
        assert_eq!(bench.editor.view.mode, Mode::Beautiful, "{kind}");
        bench.click("Reference");
        assert_eq!(bench.editor.view.mode, Mode::Reference, "{kind}");
        bench.click("Default");
        assert_eq!(bench.editor.view.mode, Mode::Beautiful, "{kind}");
        assert!(!bench.shows("Clay"), "{kind}");
    }

    // Scenes have no colours or wires for parts, but keep the light.
    bench.open("flora", "tg_english_oak_full");
    bench.click("Reference");
    bench.open("ecotope", "oak_maple_forest");
    bench.frame(vec![]);
    assert_eq!(bench.editor.view.mode, Mode::Reference);
    assert!(!bench.shows("Parts") && !bench.shows("Wire"));
}

#[test]
fn a_changed_setting_makes_a_preset_custom() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, Some(PlantStatus::Drawn));
    bench.click("LODlets");
    for (name, preset) in PRESETS {
        bench.click(name);
        assert_eq!(bench.quality(), preset, "{name}");
        assert!(!bench.shows("Custom"), "{name}");
        // The sliders must reach every value of a preset.
        for own in SETTINGS {
            let mut quality = preset;
            assert!(own.range.contains((own.value)(&mut quality)), "{name}");
        }

        let settings = SETTINGS.into_iter();
        for Setting { label, value, .. } in settings.filter(|own| (own.works_for)(Drawn::Plant)) {
            // Click near the start of the slider, right of its label.
            let row = bench.find(label).y;
            let texts = bench.frame(vec![]);
            let number = texts
                .iter()
                .find(|(text, at)| text.ends_with(" px") && (at.y - row).abs() < 6.);
            let slider = pos2(number.unwrap().1.x - 82., row);
            bench.click_at(slider);

            let (mut own, mut other) = (bench.quality(), preset);
            assert_ne!(value(&mut own), value(&mut other), "{name}: {label}");
            *value(&mut own) = *value(&mut other);
            assert_eq!(own, preset, "{label} changes something else");
            assert!(bench.shows("Custom"), "{name}: {label}");
            bench.click(name);
            assert_eq!(bench.quality(), preset);
        }
    }

    // The settings last while the menu is closed.
    bench.press(Key::Escape);
    bench.click("LODlets");
    assert_eq!(bench.quality(), ViewQuality::LOW);
}

#[test]
fn a_cubic_slider_gives_small_values_more_room() {
    let ctx = Context::default();
    let mut value = 1.;
    let mut rect = Rect::NOTHING;
    let mut frame = |events: Vec<Event>, value: &mut f32| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 100.))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.spacing_mut().slider_width = 200.;
            rect = cubic_slider(ui, value, 0.0..=64.).rect;
        });
        output.textures_delta.clear();
        rect
    };

    // Showing a value doesn't change it.
    frame(vec![], &mut value);
    let rect = frame(vec![], &mut value);
    assert_eq!(value, 1.);

    // The middle is an eighth of the way up, and the end is the largest value.
    for (x, expected, slack) in [(100., 8., 0.5), (199., 64., 0.)] {
        let pos = pos2(rect.left() + x, rect.center().y);
        for pressed in [true, false] {
            let click = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), click], &mut value);
        }
        assert!((value - expected).abs() <= slack, "{value} at {x}");
    }
}

#[test]
fn the_viewing_distance_starts_at_that_of_the_view() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, Some(PlantStatus::Drawn));
    bench.click("LODlets");
    let before = bench.editor.view;
    assert_eq!(before.plant.unwrap().distance, None);
    bench.click("Override viewing distance");
    let view = bench.editor.view;
    let chosen = view.plant.unwrap().distance.unwrap();
    assert!((chosen - distance(view, 10.)).abs() < 0.1, "{chosen}");
    assert_eq!((view.zoom, view.pan), (before.zoom, before.pan));

    // The closest view is no exception.
    bench.click("Override viewing distance");
    bench.editor.view.zoom = 12.;
    bench.click("Override viewing distance");
    let view = bench.editor.view;
    let chosen = view.plant.unwrap().distance.unwrap();
    assert!((chosen - distance(view, 10.)).abs() < 0.1, "{chosen}");

    // It means nothing for another plant.
    bench.open("flora", "tg_salal");
    bench.grown(false, Some(PlantStatus::Drawn));
    bench.frame(vec![]);
    assert_eq!(bench.editor.view.plant.unwrap().distance, None);
}

#[test]
fn budgets_and_lighting_are_view_settings() {
    let mut bench = Bench::new("tg_english_oak_full");
    bench.grown(false, Some(PlantStatus::Drawn));
    bench.click("Scene");
    assert!(bench.shows("LIGHTING"));
    bench.click("Preview with LODlets");
    // At desktop width the Scene menu leaves even the rightmost preset clear.
    assert!(bench.find("Sky occlusion").x > bench.find("Low").x);
    let before = bench.editor.view;
    bench.click("Sky occlusion");
    assert!(bench.editor.view.plant.unwrap().sky_occlusion);
    bench.click("Voxel shadows");
    assert!(bench.shows("Reset scene"));
    bench.press(Key::Escape);
    for label in ["GPU time", "Memory", "Sharpen"] {
        bench.click(label);
    }
    let changed = bench.editor.view;
    let own = changed.plant.unwrap();
    assert_eq!(changed.scene, before.scene);
    assert!(
        View {
            plant: before.plant,
            ..changed
        } == before
    );
    assert!(own.sky_occlusion && own.voxel_shadows);
    assert!(!bench.editor.library.current().dirty());
    assert_eq!(own.budget.target_ms, Some(16.));
    assert_eq!(own.budget.memory_bytes, Some(512 << 20));
    assert!(own.budget.sharpen.enabled);
    assert_eq!(own.quality, ViewQuality::MAX);
    let mut change = |label: &str, suffix: &str| {
        let row = bench.find(label).y;
        let texts = bench.frame(vec![]);
        let number = texts
            .iter()
            .find(|(text, at)| text.ends_with(suffix) && (at.y - row).abs() < 6.);
        bench.click_at(pos2(number.unwrap().1.x - 110., row));
    };
    for (label, suffix) in [
        ("GPU time", " ms"),
        ("Memory", " MiB"),
        ("Extra time", "%"),
        ("Delay", " ms"),
        ("Ramp", " ms"),
    ] {
        change(label, suffix);
    }
    let limits = bench.editor.view.plant.unwrap().budget;
    assert_ne!(limits.target_ms, own.budget.target_ms);
    assert_ne!(limits.memory_bytes, own.budget.memory_bytes);
    assert_ne!(limits.sharpen.delay, own.budget.sharpen.delay);
    assert_ne!(limits.sharpen.ramp, own.budget.sharpen.ramp);
    assert_ne!(
        limits.sharpen.extra_percent,
        own.budget.sharpen.extra_percent
    );
    bench.click("GPU time");
    bench.click("Memory");
    assert!(!bench.shows("Delay"));
    let disabled = bench.editor.view.plant.unwrap().budget;
    assert_eq!((disabled.target_ms, disabled.memory_bytes), (None, None));
    bench.click("GPU time");
    bench.click("Memory");
    assert_eq!(bench.editor.view.plant.unwrap().budget, limits);

    // Reset scene leaves the budget intact.
    bench.click("Scene");
    bench.click("Voxel shadows");
    assert!(!bench.editor.view.plant.unwrap().voxel_shadows);
    bench.click("Reset scene");
    let reset = bench.editor.view.plant.unwrap();
    assert!(!reset.sky_occlusion && !reset.voxel_shadows);
    assert_eq!(reset.budget, limits);
    bench.press(Key::Escape);
    bench.open("ecotope", "oak_maple_forest");
    bench.preview.pretend_scene(40., 0);
    assert_eq!(bench.editor.view.scene, LodletsView::default());
    bench.click("Scene");
    bench.click("Voxel shadows");
    assert!(bench.shows("Reset scene"));
    bench.press(Key::Escape);
    bench.click("LODlets");
    bench.click("GPU time");
    bench.press(Key::Escape);
    let scene = bench.editor.view.scene;
    assert!(scene.voxel_shadows && !scene.sky_occlusion);
    assert_eq!(scene.budget.target_ms, Some(16.));
    assert_eq!(scene.budget.memory_bytes, None);
    bench.click("Scene");
    bench.click("Reset scene");
    let reset = bench.editor.view.scene;
    assert!(!reset.sky_occlusion && !reset.voxel_shadows);
    assert_eq!(reset.budget, scene.budget);
    assert_eq!(bench.editor.lodlets.asset.budget, limits);
}

/// Studio itself, drawn into a picture instead of a window.
pub(in crate::studio::ui) struct Hidden {
    pub app: App,
    output: bevy::prelude::Handle<Picture>,
}

impl Hidden {
    fn new() -> Self {
        Self::sized([1440, 900])
    }

    /// The same with an interface this many pixels wide and high.
    pub fn sized([width, height]: [u32; 2]) -> Self {
        let mut app = App::new();
        let plugins = bevy::prelude::DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..Default::default()
            })
            .set(AssetPlugin::default())
            .disable::<WinitPlugin>()
            .disable::<PipelinedRenderingPlugin>();
        app.add_plugins((plugins, EguiPlugin::default(), PreviewPlugin))
            .insert_resource(Editor::new(Library::open(None)))
            .add_systems(EguiPrimaryContextPass, editor);
        while app.plugins_state() == PluginsState::Adding {
            std::thread::sleep(Duration::from_millis(5));
        }
        app.finish();
        app.cleanup();

        // Point the interface's camera at a picture once it exists.
        app.update();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let output = Picture::new_target_texture(width, height, format, None);
        let output = app
            .world_mut()
            .resource_mut::<Assets<Picture>>()
            .add(output);
        let mut cameras = app.world_mut().query_filtered::<Entity, With<Camera2d>>();
        let camera = cameras.single(app.world()).unwrap();
        let target = RenderTarget::Image(output.clone().into());
        // Only a camera without a window has a tone mapping pass, which egui
        // can't draw before.
        let mut camera = app.world_mut().entity_mut(camera);
        camera.insert((target, Tonemapping::None));
        Self { app, output }
    }

    pub fn editor(&mut self) -> bevy::prelude::Mut<'_, Editor> {
        self.app.world_mut().resource_mut()
    }

    pub fn preview(&self) -> &Preview {
        self.app.world().resource()
    }

    /// Runs frames until `done`, for at most two minutes.
    pub fn wait(&mut self, what: &str, done: impl Fn(&Preview) -> bool) {
        let start = Instant::now();
        // What the preview reports lags a few frames behind the interface.
        for _ in 0..5 {
            self.app.update();
        }
        while !done(self.preview()) {
            assert!(start.elapsed().as_secs() < 120, "still waiting for {what}");
            self.app.update();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn status(&self) -> Option<PlantStatus> {
        self.preview().plant_status()
    }

    /// Saves a picture of the whole interface if there is a folder for it.
    fn shoot(&mut self, folder: Option<&PathBuf>, name: &str) {
        let Some(folder) = folder else { return };
        // Menus take a moment to fade in.
        for _ in 0..20 {
            self.app.update();
            std::thread::sleep(Duration::from_millis(10));
        }
        let picture = self.capture();
        picture
            .save(folder.join(format!("studio_{name}.png")))
            .unwrap();
    }

    /// The interface as it is in the next frame.
    fn capture(&mut self) -> RgbaImage {
        let (tx, rx) = channel();
        let shot = Screenshot::image(self.output.clone());
        let send = move |shot: On<ScreenshotCaptured>| {
            let picture = shot.image.clone().try_into_dynamic().unwrap();
            tx.send(picture.to_rgba8()).unwrap();
        };
        self.app.world_mut().spawn(shot).observe(send);
        for _ in 0..1000 {
            self.app.update();
            if let Ok(picture) = rx.try_recv() {
                return picture;
            }
        }
        panic!("no picture arrives");
    }

    /// The preview alone, without the interface around it.
    pub fn capture_preview(&mut self) -> RgbaImage {
        let handle = self.preview().main.handle.clone();
        let pictures = self.app.world().resource::<Assets<Picture>>();
        let size = pictures.get(&handle).unwrap().size();
        let (tx, rx) = channel();
        let send = move |read: On<ReadbackComplete>| {
            // The receiver only takes the first.
            let _ = tx.send(read.data.clone());
        };
        let mut reader = self.app.world_mut().spawn(Readback::texture(handle));
        let reader = reader.observe(send).id();
        for _ in 0..1000 {
            self.app.update();
            let Ok(data) = rx.try_recv() else { continue };
            self.app.world_mut().despawn(reader);

            // Rows can end in padding.
            let rows = data.chunks_exact(data.len() / size.y as usize);
            let pixels = rows.flat_map(|row| &row[..4 * size.x as usize]);
            return RgbaImage::from_raw(size.x, size.y, pixels.copied().collect()).unwrap();
        }
        panic!("no picture arrives");
    }
}

/// How much the colours of two pictures differ on average, from 0 to 255, in the
/// part of the viewport that no menu covers.
fn difference(a: &RgbaImage, b: &RgbaImage) -> f32 {
    let (mut sum, mut count) = (0., 0.);
    for (x, y) in (300..760).flat_map(|x| (120..800).map(move |y| (x, y))) {
        let (a, b) = (a.get_pixel(x, y), b.get_pixel(x, y));
        sum += (0..3).map(|c| f32::from(a[c].abs_diff(b[c]))).sum::<f32>();
        count += 3.;
    }
    sum / count
}

/// Opens Studio without a window, and follows a plant through the menu. Set
/// `PROCGENA_SCENE_IMAGES` to a folder to save pictures of it, and
/// `PROCGENA_PLANTS` to another plant's key. Delete the plant's saved model
/// first for a picture of the menu while it waits.
#[test]
#[ignore = "requires a GPU"]
fn studio_draws_a_plant_with_lodlets_while_the_menu_is_open() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let folder = folder.as_ref();
    let name = std::env::var("PROCGENA_PLANTS").unwrap_or("tg_salal".into());
    let mut studio = Hidden::new();
    let open = |studio: &mut Hidden, key: &str| {
        let mut editor = studio.editor();
        let id = editor.library.find("flora", key, true).unwrap();
        editor.select(id);
        let shown = editor.displayed().clone();
        studio.wait(key, |own| {
            own.takes_lodlets(&shown).is_some() && own.dimensions(&shown).is_some()
        });
    };
    let drawn = |own: &Preview| own.plant_status() == Some(PlantStatus::Drawn) && own.settled();

    // Closed, then waiting for the model, then drawn with it.
    open(&mut studio, &name);
    assert!(studio.editor().lodlets.offered.is_some());
    assert_eq!(studio.status(), None);
    studio.shoot(folder, "closed");
    studio.editor().lodlets.open = true;
    studio.app.update();
    studio.app.update();
    assert_eq!(studio.status(), Some(PlantStatus::Building));
    studio.shoot(folder, "building");

    // The first picture of the model isn't a coarse one that gets finer later.
    let start = Instant::now();
    while studio.status() != Some(PlantStatus::Drawn) {
        assert!(start.elapsed().as_secs() < 200, "the model never comes");
        studio.app.update();
    }
    let first = studio.capture();
    studio.wait("the model", drawn);
    let settled = studio.capture();
    let change = difference(&first, &settled);
    studio.editor().lodlets.asset.distance = Some(200.);
    studio.wait("a coarse picture", drawn);
    let coarse = difference(&studio.capture(), &settled);
    eprintln!("{change} at first, {coarse} for a coarse picture");
    assert!(change < 0.4 * coarse, "{change} of {coarse}");
    studio.editor().lodlets.asset.distance = None;
    studio.wait("the finer picture", drawn);
    studio.shoot(folder, "drawn");
    let near = studio.preview().lodlets_counts().unwrap();

    // Other settings don't bake again.
    studio.editor().lodlets.asset.quality = ViewQuality::LOW;
    studio.editor().lodlets.asset.distance = Some(60.);
    for _ in 0..5 {
        studio.app.update();
        assert_eq!(studio.status(), Some(PlantStatus::Drawn));
    }
    studio.wait("the far view", drawn);
    studio.shoot(folder, "far");
    let far = studio.preview().lodlets_counts().unwrap();
    eprintln!("{near:?} triangles and voxels up close, {far:?} from afar");
    assert!(far[0] < near[0] && far[1] < near[1] && far[1] > 0);

    // An edit does.
    let seed = studio.editor().library.current().current.seed();
    let edited = studio.editor().library.current().current.seeded(seed + 1);
    studio.editor().library.selected().edit(edited, false);
    for _ in 0..3 {
        studio.app.update();
    }
    assert_eq!(studio.status(), Some(PlantStatus::Building));
    studio.wait("the edited model", drawn);

    // Closing the menu brings back the usual view, even before the model is there.
    studio.editor().library.selected().undo();
    studio.app.update();
    studio.editor().lodlets.open = false;
    studio.wait("the usual view", |own| own.plant_status().is_none());
    assert_eq!(studio.preview().lodlets_counts(), None);
    assert!(studio.editor().lodlets.offered.is_some());

    // A plant with cards closes it.
    studio.editor().lodlets.open = true;
    let mut flat = studio.editor().library.current().current.clone();
    std::sync::Arc::make_mut(&mut flat.value)["recipe"]["detail"] = "balanced".into();
    studio.editor().library.selected().edit(flat.clone(), false);
    studio.wait("the plant with cards", |own| {
        own.takes_lodlets(&flat) == Some(false)
    });
    studio.app.update();
    assert!(!studio.editor().lodlets.open && studio.editor().lodlets.offered.is_none());
    studio.shoot(folder, "cards");
}

/// Follows other things through the menu, and checks that a farther view of each
/// has less to draw. Set `PROCGENA_SCENE_IMAGES` to a folder to save pictures, and
/// `PROCGENA_SCENES` to a list such as `stone/boulder ecotope/tg_oak_woodland`
/// to draw those instead. Building the models of a scene can take minutes.
#[test]
#[ignore = "requires a GPU"]
fn studio_draws_other_things_with_the_menu_open() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let folder = folder.as_ref();
    let names = std::env::var("PROCGENA_SCENES");
    let names = names.unwrap_or("stone/boulder deadwood/mossy_log".into());
    let mut studio = Hidden::new();
    for name in names.split_whitespace() {
        let (kind, key) = name.split_once('/').unwrap();
        let scene = matches!(kind, "ecotope" | "biome");
        let mut editor = studio.editor();
        let id = editor.library.find(kind, key, true).unwrap();
        editor.select(id);
        let shown = editor.displayed().clone();
        // All of a Biome at once is too far away for any triangles.
        editor.view.zoom = if kind == "biome" { 100. } else { 1. };
        let ready = |own: &Preview| {
            own.settled()
                && match scene {
                    true => own.scene_distance().is_some() && own.lodlets_counts().is_some(),
                    false => own.takes_lodlets(&shown).is_some(),
                }
        };
        studio.wait(name, ready);
        studio.editor().lodlets.open = true;
        let drawn = |own: &Preview| own.lodlets_counts().is_some() && own.settled();
        studio.wait("the models", drawn);
        studio.shoot(folder, &format!("{key}_near"));
        let near = studio.preview().lodlets_counts().unwrap();

        // Imitate a distance ten times as large.
        let preview = studio.preview();
        let own = match scene {
            true => preview.scene_distance().unwrap(),
            false => {
                let (size, _) = preview.dimensions(&shown).unwrap();
                distance(View::default(), size.into_iter().fold(0., f32::max))
            }
        };
        let mut editor = studio.editor();
        let menu = &mut editor.lodlets;
        let view = match scene {
            true => &mut menu.scene,
            false => &mut menu.asset,
        };
        view.distance = Some(10. * own);
        studio.wait("the far view", drawn);
        studio.shoot(folder, &format!("{key}_far"));
        let far = studio.preview().lodlets_counts().unwrap();
        eprintln!("{name}: {near:?} triangles and voxels, {far:?} from ten times as far");
        assert!(far[0] < near[0], "{name}");
        assert!(kind != "stone" || near[1] == 0, "{name} has cubes");
    }
}

/// Exercise the controls on one retained specimen with the real render device.
/// Capture the preview itself so a moving label can't look like a lighting change.
#[test]
#[ignore = "requires a GPU"]
fn studio_compares_lighting_and_budgets_in_place() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let mut studio = Hidden::new();
    let shown = {
        let mut editor = studio.editor();
        let id = editor
            .library
            .find("flora", "tg_english_oak_full", true)
            .unwrap();
        editor.select(id);
        editor.displayed().clone()
    };
    studio.wait("the oak", |preview| {
        preview.takes_lodlets(&shown) == Some(true)
    });
    studio.editor().lodlets.open = true;
    let ready =
        |preview: &Preview| preview.plant_status() == Some(PlantStatus::Drawn) && preview.settled();
    studio.wait("the model", ready);
    let original = studio.editor().view;
    let mut picture = |sky, shadows, name: &str| {
        {
            let mut editor = studio.editor();
            let settings = &mut editor.lodlets.asset;
            settings.sky_occlusion = sky;
            settings.voxel_shadows = shadows;
        }
        studio.wait(name, ready);
        assert_eq!(studio.preview().baking(), 0);
        let view = studio.editor().view;
        assert!(
            View {
                plant: original.plant,
                ..view
            } == original
        );
        let image = studio.capture_preview();
        if let Some(folder) = &folder {
            image.save(folder.join(format!("oak_{name}.png"))).unwrap();
        }
        let brightness = image
            .pixels()
            .map(|pixel| pixel.0[..3].iter().map(|&v| u64::from(v)).sum::<u64>())
            .sum::<u64>();
        (
            brightness,
            studio.preview().lodlets_report().unwrap().1.extra,
        )
    };
    let (plain, base) = picture(false, false, "plain");
    let (sky, with_sky) = picture(true, false, "sky");
    let (sun, with_sun) = picture(false, true, "sun");
    let (both, shared) = picture(true, true, "both");
    let (again, restored) = picture(false, false, "restored");
    assert!(shared > base);
    assert_eq!((with_sky, with_sun), (shared, shared));
    assert_eq!(restored, base);
    eprintln!("Brightness sums: {plain} {sky} {sun} {both} {again}");
    let noise = plain.abs_diff(again);
    assert!(sky + noise < plain && sun + noise < plain);
    assert!(both < sky && both < sun);

    let full = studio.preview().lodlets_report().unwrap().1.models;
    // A tiny working set still renders the pinned fallback. Give Sharpen
    // enough time to start after the ordinary 32 frames of anti-aliasing.
    {
        let mut editor = studio.editor();
        let budget = &mut editor.lodlets.asset.budget;
        budget.memory_bytes = Some(1 << 20);
        budget.target_ms = Some(0.1);
        budget.sharpen.enabled = true;
        budget.sharpen.delay = Duration::from_millis(1000);
        budget.sharpen.ramp = Duration::from_secs(2);
    }
    studio.wait("the limited view", ready);
    let (timing, memory) = studio.preview().lodlets_report().unwrap();
    eprintln!("Limited view {timing:?} {memory:?}");
    assert!(memory.total() > 1 << 20);
    assert!(
        memory.models > 0 && memory.models < full,
        "{memory:?} vs {full}"
    );
    assert!(
        studio
            .preview()
            .lodlets_counts()
            .unwrap()
            .iter()
            .sum::<u64>()
            > 0
    );
    if timing.unsupported {
        assert_eq!(timing.step, 0);
    } else {
        assert!(timing.measured_ms.is_some());
        assert!(timing.step > 0);
        assert!(timing.sharpen_step.is_some());
        assert_eq!(timing.target_ms, Some(0.2));
    }
    studio.shoot(folder.as_ref(), "limited");

    // With room in the ordinary budget, recover the preset without Sharpen.
    studio.editor().lodlets.asset.budget = Budget {
        target_ms: Some(100.),
        ..Budget::default()
    };
    studio.wait("ordinary recovery", ready);
    let (recovered, resident) = studio.preview().lodlets_report().unwrap();
    eprintln!(
        "Model bytes (full, limited, recovered) {full} {} {}",
        memory.models, resident.models
    );
    assert!(resident.models > memory.models);
    assert_eq!(recovered.step, 0);
    assert_eq!(recovered.sharpen_step, None);
    if !timing.unsupported {
        assert!(recovered.measured_ms.is_some());
    }

    // The light grid adds a separate GPU interval to the same frame budget.
    // Exercise it with both limits active and no change of camera or model.
    {
        let mut editor = studio.editor();
        let settings = &mut editor.lodlets.asset;
        settings.sky_occlusion = true;
        settings.voxel_shadows = true;
        settings.budget.target_ms = Some(16.);
        settings.budget.memory_bytes = Some(512 << 20);
        settings.budget.sharpen.enabled = true;
    }
    studio.wait("lighting under budget", ready);
    let (lit, used) = studio.preview().lodlets_report().unwrap();
    assert!(lit.unsupported || lit.measured_ms.is_some());
    assert!(used.extra > base);
    assert_eq!(studio.preview().baking(), 0);
    studio.shoot(folder.as_ref(), "budgets");
    if folder.is_some() {
        let world = studio.app.world_mut();
        let mut contexts = world.query::<&mut bevy_egui::EguiContext>();
        let mut context = contexts.single_mut(world).unwrap();
        Popup::open_id(context.get_mut(), Id::new("scene menu"));
        studio.shoot(folder.as_ref(), "lighting");
    }

    studio.editor().lodlets.asset = LodletsView::default();
    studio.wait("the selected quality", ready);
    assert_eq!(
        studio.preview().lodlets_report().unwrap().0,
        Timing::default()
    );
    assert_eq!(studio.editor().displayed(), &shown);
}
