//! Shared GPU access for generating, placing and drawing assets.

use std::ops::Deref;

use bevy::app::{App, First, Plugin, PreStartup};
use bevy::ecs::prelude::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use procgena_specimen::gpu::Compute;

/// The [`Compute`] context for Bevy's renderer. Use it to generate and place
/// assets on the GPU that draws them. This resource is available in both the
/// main world and the render world while the app has a renderer.
///
/// Call [`install`](Self::install) from each plugin that uses this resource.
///
/// Read the resource each time you start work. If Bevy replaces the renderer
/// after losing access to the GPU, a saved clone still refers to the old
/// context. Before reusing GPU buffers, check that their context matches
/// the current one with [`Compute::is_same`].
#[derive(Resource, Clone, Debug)]
pub struct RenderCompute(Compute);

impl RenderCompute {
    /// Makes [`RenderCompute`] available when the renderer is ready. You can
    /// call this more than once, even before adding Bevy's `RenderPlugin`.
    pub fn install(app: &mut App) {
        if !app.is_plugin_added::<RenderComputePlugin>() {
            app.add_plugins(RenderComputePlugin);
        }
    }
}

impl Deref for RenderCompute {
    type Target = Compute;

    fn deref(&self) -> &Compute {
        &self.0
    }
}

/// Keeps [`RenderCompute`] in sync with Bevy's renderer.
struct RenderComputePlugin;

impl Plugin for RenderComputePlugin {
    fn build(&self, app: &mut App) {
        // Create the context in time for `Startup`, before `First` runs.
        app.add_systems(PreStartup, run_renew)
            .add_systems(First, run_renew);
    }

    fn finish(&self, app: &mut App) {
        // Wait until all plugins have built before looking for `RenderApp`.
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, extract);
        }
    }
}

/// Both schedules share one cached [`renew`] system so they see each change
/// to the device or queue only once.
fn run_renew(world: &mut World) -> Result {
    world.run_system_cached(renew)?;
    Ok(())
}

/// Replaces the context when the device or queue changes. Removes it if
/// either is missing.
fn renew(
    mut commands: Commands,
    device: Option<Res<RenderDevice>>,
    queue: Option<Res<RenderQueue>>,
    compute: Option<Res<RenderCompute>>,
) {
    let (Some(device), Some(queue)) = (device, queue) else {
        if compute.is_some() {
            commands.remove_resource::<RenderCompute>();
        }
        return;
    };
    if compute.is_none() || device.is_changed() || queue.is_changed() {
        let compute = Compute::new(device.wgpu_device(), &queue);
        commands.insert_resource(RenderCompute(compute));
    }
}

/// Updates or removes the render world's context to match the main world.
fn extract(
    mut commands: Commands,
    main: Extract<Option<Res<RenderCompute>>>,
    current: Option<Res<RenderCompute>>,
) {
    match (&*main, current) {
        (Some(main), Some(current)) if current.is_same(main) => {}
        (Some(main), _) => commands.insert_resource(RenderCompute::clone(main)),
        (None, Some(_)) => commands.remove_resource::<RenderCompute>(),
        (None, None) => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::app::SubApp;
    use bevy::prelude::*;
    use bevy::render::MainWorld;
    use bevy::render::renderer::initialize_renderer;
    use bevy::render::settings::{Backends, RenderResources, WgpuSettings};
    use bevy::tasks::block_on;

    use super::*;

    /// Creates a fresh GPU device and queue for each simulated renderer.
    pub(crate) fn open_renderer() -> (RenderDevice, RenderQueue) {
        let RenderResources(device, queue, ..) = block_on(initialize_renderer(
            Backends::all(),
            None,
            None,
            &WgpuSettings::default(),
        ));
        (device, queue)
    }

    /// Captures the current context for comparison across frames.
    fn compute(app: &App) -> RenderCompute {
        app.world().resource::<RenderCompute>().clone()
    }

    #[test]
    fn the_context_is_kept_until_the_renderer_is_replaced() {
        #[derive(Resource)]
        struct AtStartup(RenderCompute);

        // Without a renderer there is no context.
        let mut app = App::new();
        RenderCompute::install(&mut app);
        RenderCompute::install(&mut app);
        app.add_plugins(MinimalPlugins);
        app.world_mut().run_schedule(First);
        assert!(!app.world().contains_resource::<RenderCompute>());

        // Startup systems and later frames share the same context.
        let (device, queue) = open_renderer();
        app.insert_resource(device).insert_resource(queue);
        app.add_systems(
            Startup,
            |mut commands: Commands, compute: Res<RenderCompute>| {
                commands.insert_resource(AtStartup(compute.clone()));
            },
        );
        app.update();
        let first = compute(&app);
        assert!(app.world().resource::<AtStartup>().0.is_same(&first));
        app.update();
        app.update();
        assert!(compute(&app).is_same(&first));

        // Replacing the renderer changes the context exactly once.
        let (device, queue) = open_renderer();
        app.insert_resource(device).insert_resource(queue);
        app.update();
        let second = compute(&app);
        assert!(!second.is_same(&first));
        app.update();
        assert!(compute(&app).is_same(&second));

        // Restoring the device after removal creates a fresh context.
        let device = app.world_mut().remove_resource::<RenderDevice>().unwrap();
        app.update();
        assert!(!app.world().contains_resource::<RenderCompute>());
        app.insert_resource(device);
        app.update();
        assert!(!compute(&app).is_same(&second));
    }

    #[test]
    fn a_renderer_replaced_while_the_context_is_renewed_is_not_missed() {
        #[derive(Resource)]
        struct Next(RenderDevice, RenderQueue);

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        RenderCompute::install(&mut app);
        let (device, queue) = open_renderer();
        app.insert_resource(device).insert_resource(queue);
        app.update();
        let first = compute(&app);

        // Queue the replacement in `First`, where `renew` also runs.
        let (device, queue) = open_renderer();
        app.insert_resource(Next(device, queue));
        app.add_systems(First, |mut commands: Commands, next: Option<Res<Next>>| {
            if let Some(next) = next {
                commands.insert_resource(next.0.clone());
                commands.insert_resource(next.1.clone());
                commands.remove_resource::<Next>();
            }
        });
        app.update();
        app.update();
        let second = compute(&app);
        assert!(!second.is_same(&first));
        app.update();
        assert!(compute(&app).is_same(&second));
    }

    #[test]
    fn the_render_world_has_the_main_worlds_context() {
        // Install before the render app exists.
        let mut app = App::new();
        RenderCompute::install(&mut app);
        app.add_plugins(MinimalPlugins);
        let mut render_app = SubApp::new();
        render_app.init_schedule(ExtractSchedule);
        render_app.set_extract(|main, render| {
            // Give extraction temporary access to the main world.
            render.insert_resource(MainWorld::default());
            std::mem::swap(main, &mut render.resource_mut::<MainWorld>());
            render.run_schedule(ExtractSchedule);
            std::mem::swap(main, &mut render.resource_mut::<MainWorld>());
            render.remove_resource::<MainWorld>();
        });
        app.insert_sub_app(RenderApp, render_app);
        app.finish();
        app.cleanup();
        let extracted = |app: &App| {
            let world = app.sub_app(RenderApp).world();
            world.get_resource::<RenderCompute>().cloned()
        };

        // Check both worlds before and after each renderer change.
        app.update();
        assert!(extracted(&app).is_none());
        for _ in 0..2 {
            let (device, queue) = open_renderer();
            app.insert_resource(device).insert_resource(queue);
            app.update();
            let render = extracted(&app).expect("extracted");
            assert!(render.is_same(&compute(&app)));
        }
        app.world_mut().remove_resource::<RenderDevice>();
        app.update();
        assert!(extracted(&app).is_none());
    }
}
