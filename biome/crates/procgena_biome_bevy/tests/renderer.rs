//! Checks that replacing the renderer triggers fresh placement for every
//! Ecotope layer. This test runs separately because all placements in a
//! process share the same GPU context setting.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::app::SubApp;
use bevy::math::DVec2;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::renderer::{RenderDevice, initialize_renderer};
use bevy::render::settings::{Backends, RenderResources, WgpuSettings};
use bevy::tasks::block_on;
use procgena_biome::{EcotopeError, EcotopeRecipe, PlacementArea};
use procgena_biome_bevy::{EcotopeFinished, EcotopeParams, EcotopePlugin, EcotopeSummary};
use procgena_core::FlatGround;
use procgena_core::library::{Library, assets_dir};

/// Placement results in order of completion.
#[derive(Resource, Default)]
struct Finished(Vec<Result<EcotopeSummary, EcotopeError>>);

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

/// Runs `app` until placement number `count` finishes and returns its summary.
fn finish(app: &mut App, count: usize) -> EcotopeSummary {
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.world().resource::<Finished>().0.len() < count {
        assert!(
            Instant::now() < deadline,
            "placement {count} did not finish"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    let finished = &app.world().resource::<Finished>().0;
    finished[count - 1].clone().expect("the Ecotope is placed")
}

#[test]
fn an_ecotope_is_drawn_again_on_a_new_renderer() {
    // An empty render app tells the plugin to wait for a GPU context.
    let mut app = App::new();
    app.insert_sub_app(RenderApp, SubApp::new());
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<Finished>()
        .add_observer(|event: On<EcotopeFinished>, mut all: ResMut<Finished>| {
            all.0.push(event.result.clone());
        })
        .add_plugins(EcotopePlugin);
    let old = open_renderer(&mut app);

    // Place the Ecotope on the first renderer.
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library.load_assets(&assets_dir()).unwrap();
    let recipe = library
        .resolve::<EcotopeRecipe>("pine_forest_floor")
        .unwrap();
    app.world_mut().spawn(EcotopeParams {
        ecotope: Arc::new(recipe.ecotope.clone()),
        seed: recipe.ecotope.default_seed,
        base_seed: 0,
        ground: Arc::new(FlatGround),
        area: PlacementArea::new(DVec2::ZERO, Vec2::splat(16.0)),
        coverage: None,
        patch: None,
        read_copies: false,
    });
    let before = finish(&mut app, 1);
    assert!(before.copies() > 0);

    // Even with unchanged settings, every layer needs new GPU buffers.
    let new = open_renderer(&mut app);
    old.wgpu_device().destroy();
    assert!(
        old.wgpu_device() != new.wgpu_device(),
        "the renderer still uses the old device"
    );
    let after = finish(&mut app, 2);
    assert_eq!(after.copies(), before.copies());
    assert!(after.layers.iter().all(|layer| layer.redrawn));
}
