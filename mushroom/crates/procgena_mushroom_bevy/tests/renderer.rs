//! Checks that mushrooms can still be generated after a renderer change.
//! This test runs separately because generation sets the GPU context for
//! all Ecotope placements in the process.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::renderer::{RenderDevice, initialize_renderer};
use bevy::render::settings::{Backends, RenderResources, WgpuSettings};
use bevy::tasks::block_on;
use procgena_core_bevy::AssetLibrary;
use procgena_mushroom::MushroomRecipe;
use procgena_mushroom_bevy::{MushroomFinished, MushroomParams, MushroomPlugin};

/// One entry per build, with an error message on failure or `None` on success.
#[derive(Resource, Default)]
struct Finished(Vec<Option<String>>);

/// Installs a fresh GPU device and queue in `app` and returns the device.
fn open_renderer(app: &mut App) -> RenderDevice {
    let RenderResources(device, queue, ..) = block_on(initialize_renderer(
        Backends::all(),
        None,
        None,
        &WgpuSettings::default(),
    ));
    app.insert_resource(device.clone()).insert_resource(queue);
    device
}

/// Starts a build from recipe `key` and waits for `count` builds in total.
fn build(app: &mut App, key: &str, count: usize) {
    let recipe = app
        .world()
        .resource::<AssetLibrary>()
        .resolve::<MushroomRecipe>(key)
        .unwrap();
    app.world_mut().spawn(MushroomParams::recipe(&recipe));
    let deadline = Instant::now() + Duration::from_secs(60);
    while app.world().resource::<Finished>().0.len() < count {
        assert!(Instant::now() < deadline, "the build did not finish");
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn mushrooms_are_built_on_a_new_renderer() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<bevy::shader::Shader>()
        .init_resource::<Finished>()
        .add_observer(
            |event: On<MushroomFinished>, mut finished: ResMut<Finished>| {
                let error = event.result.as_ref().err();
                finished.0.push(error.map(|error| format!("{error:?}")));
            },
        )
        .add_plugins(MushroomPlugin {
            impostor: None,
            textures: false,
            ..default()
        });

    // Build a mushroom on the first renderer.
    let old = open_renderer(&mut app);
    build(&mut app, "fly_agaric", 1);
    assert_eq!(app.world().resource::<Finished>().0, [None]);

    // Destroy the old device so the next build must use the new one.
    open_renderer(&mut app);
    old.wgpu_device().destroy();
    build(&mut app, "button", 2);
    assert_eq!(app.world().resource::<Finished>().0, [None, None]);
}
