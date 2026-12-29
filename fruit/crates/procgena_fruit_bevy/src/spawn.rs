//! Growing a cluster from an entity's settings and spawning its game-level
//! and lower meshes.

use std::sync::Arc;

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use procgena_core::chain::Lod;
use procgena_core::chain::{DistanceChain, Step, ViewScale};
use procgena_core::{LodRange, Quality};
use procgena_core_bevy::{LodQuality, RenderCompute, visibility_range};
use procgena_fruit::gpu::Compute;
use procgena_fruit::{Fruit, FruitOptions, FruitRecipe, OptionsError};

use crate::{fruit_material, fruit_mesh};

/// The settings of the cluster this entity draws. Changing or replacing
/// the component grows the cluster again.
///
/// The cluster is the first specimen of its pool, grown with its settings'
/// own [`default_seed`](FruitOptions::default_seed).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, Visibility)]
pub struct FruitParams(pub Arc<FruitOptions>);

impl FruitParams {
    /// Draws a cluster with `options`.
    pub fn new(options: FruitOptions) -> Self {
        Self(Arc::new(options))
    }

    /// Draws the cluster of a built-in or loaded recipe.
    pub fn recipe(recipe: &FruitRecipe) -> Self {
        Self::new(recipe.fruit.clone())
    }
}

/// One mesh step of a drawn cluster, a child of the entity with
/// [`FruitParams`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FruitPart {
    /// The step: [`Step::Game`] or [`Step::Lower`].
    pub step: Step,
}

/// Triggered on an entity with [`FruitParams`] after its cluster was grown
/// and its meshes spawned, or with the settings' error.
#[derive(EntityEvent, Debug, Clone)]
pub struct FruitFinished {
    /// The entity whose cluster was grown.
    pub entity: Entity,
    /// The number of vertices and triangles of the game-level mesh, then
    /// of the lower mesh, or why the cluster couldn't be grown. On an error
    /// the old meshes stay.
    pub result: Result<[(usize, usize); 2], OptionsError>,
}

/// The fade bands of the game-level and lower meshes of a cluster or a
/// single piece `size` metres across, seen through a [`ViewScale::DEFAULT`]
/// camera at `quality`: the shared [`DistanceChain`]'s, with the lower mesh
/// drawn until the cull, as neither has an impostor on its own.
pub(crate) fn mesh_ranges(size: f32, quality: Quality) -> [LodRange; 2] {
    let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
    let [game, lower, impostor] = DistanceChain::DEFAULT.ranges(factor, quality);
    let lower = LodRange {
        fade_in: lower.fade_in,
        fade_out: impostor.fade_out,
    };
    [game, lower]
}

/// Grows the clusters whose settings changed, replacing their meshes.
pub(crate) fn build_changed(
    changed: Query<(Entity, &FruitParams, Option<&Children>), Changed<FruitParams>>,
    parts: Query<(), With<FruitPart>>,
    quality: Option<Res<LodQuality>>,
    compute: Option<Res<RenderCompute>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let quality = quality.map_or(Quality::High, |q| q.0);
    for (entity, params, children) in &changed {
        let result = (|| {
            let gpu = match &compute {
                Some(compute) => Compute::clone(compute),
                None => Compute::headless().map_err(OptionsError::Gpu)?,
            };
            let fruit = Fruit::with_compute(&gpu, (*params.0).clone(), params.0.default_seed, 0)?;
            let detail = fruit.lod();
            let lod = Lod {
                game: fruit.mesh_with(&gpu, &detail.game)?,
                lower: fruit.mesh_with(&gpu, &detail.lower)?,
            };
            Ok((fruit, lod))
        })();
        let (fruit, lod) = match result {
            Ok(pair) => pair,
            Err(error) => {
                commands.trigger(FruitFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
        };

        // Replace the old meshes.
        for child in children.into_iter().flatten() {
            if parts.contains(*child) {
                commands.entity(*child).despawn();
            }
        }

        // One child per mesh step, fading by distance for this cluster's size.
        let ranges = mesh_ranges(fruit.size(), quality);
        let material = materials.add(fruit_material(fruit.options()));
        for (step, mesh) in lod.meshes() {
            if mesh.indices.is_empty() {
                continue;
            }
            let mut part = commands.spawn((
                FruitPart { step },
                Mesh3d(meshes.add(fruit_mesh(mesh))),
                MeshMaterial3d(material.clone()),
                ChildOf(entity),
            ));
            let range = &ranges[step.index()];
            if !range.is_always() {
                let range: VisibilityRange = visibility_range(range);
                part.insert(range);
            }
        }
        let sizes = lod
            .meshes()
            .map(|(_, mesh)| (mesh.vertex_count(), mesh.triangle_count()));
        commands.trigger(FruitFinished {
            entity,
            result: Ok(sizes),
        });
    }
}

#[cfg(test)]
mod tests {
    use procgena_core::recipe::Recipe;
    use procgena_core_bevy::AssetLibrary;

    use super::*;

    /// The built-in recipe `key` of kind `P` in `app`'s library.
    fn recipe<P: Recipe>(app: &App, key: &str) -> Arc<P> {
        app.world()
            .resource::<AssetLibrary>()
            .resolve::<P>(key)
            .unwrap()
    }

    /// An app that grows clusters, without a window or renderer.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::shader::Shader>()
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_plugins(crate::FruitPlugin);
        app
    }

    /// The steps of every spawned part, game level first.
    fn parts(app: &mut App) -> Vec<Step> {
        let mut steps: Vec<Step> = app
            .world_mut()
            .query::<&FruitPart>()
            .iter(app.world())
            .map(|p| p.step)
            .collect();
        steps.sort_unstable_by_key(|step| step.index());
        steps
    }

    #[test]
    fn both_mesh_steps_spawn_once_and_are_replaced_on_change() {
        let mut app = app();
        let apple = recipe::<FruitRecipe>(&app, "apple");
        let entity = app.world_mut().spawn(FruitParams::recipe(&apple)).id();
        app.update();
        let both = vec![Step::Game, Step::Lower];
        assert_eq!(parts(&mut app), both);

        let bloom = recipe::<procgena_fruit::FlowerRecipe>(&app, "dogwood_bloom");
        app.world_mut()
            .entity_mut(entity)
            .insert(FruitParams::new(bloom.flower.clone()));
        app.update();
        app.update();
        assert_eq!(parts(&mut app), both);
    }

    /// The lower mesh takes over where the shared chain switches for the
    /// cluster's size, and is drawn until the cull.
    #[test]
    fn the_lower_mesh_is_drawn_from_the_chain_switch_to_the_cull() {
        let size = 0.1;
        let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
        let [game, lower] = mesh_ranges(size, Quality::High);
        let [chain_game, chain_lower, impostor] =
            DistanceChain::DEFAULT.ranges(factor, Quality::High);
        assert_eq!(game, chain_game);
        assert_eq!(lower.fade_in, chain_lower.fade_in);
        assert_eq!(lower.fade_out, impostor.fade_out);
    }

    #[test]
    fn invalid_settings_report_an_error_and_keep_the_old_cluster() {
        let mut app = app();
        let apple = recipe::<FruitRecipe>(&app, "apple");
        let entity = app.world_mut().spawn(FruitParams::recipe(&apple)).id();
        app.update();
        let before = parts(&mut app);

        let errors = std::sync::Arc::new(std::sync::Mutex::new(0));
        let seen = errors.clone();
        app.world_mut()
            .entity_mut(entity)
            .observe(move |finished: On<FruitFinished>| {
                if finished.result.is_err() {
                    *seen.lock().unwrap() += 1;
                }
            });
        let mut bad = apple.fruit.clone();
        bad.maturity = 2.0;
        app.world_mut()
            .entity_mut(entity)
            .insert(FruitParams::new(bad));
        app.update();
        app.update();
        assert_eq!(*errors.lock().unwrap(), 1);
        assert_eq!(parts(&mut app), before);
    }

    /// Installs a fresh GPU device and queue in `app` and returns the device.
    fn open_renderer(app: &mut App) -> bevy::render::renderer::RenderDevice {
        use bevy::render::renderer::initialize_renderer;
        use bevy::render::settings::{Backends, RenderResources, WgpuSettings};

        let RenderResources(device, queue, ..) = bevy::tasks::block_on(initialize_renderer(
            Backends::all(),
            None,
            None,
            &WgpuSettings::default(),
        ));
        app.insert_resource(device.clone()).insert_resource(queue);
        device
    }

    #[test]
    fn clusters_grow_on_a_new_renderer() {
        #[derive(Resource, Default)]
        struct Finished(Vec<Option<OptionsError>>);

        // Grow a cluster on the first renderer.
        let mut app = app();
        app.init_resource::<Finished>().add_observer(
            |event: On<FruitFinished>, mut finished: ResMut<Finished>| {
                finished.0.push(event.result.clone().err());
            },
        );
        let old = open_renderer(&mut app);
        let apple = recipe::<FruitRecipe>(&app, "apple");
        app.world_mut().spawn(FruitParams::recipe(&apple));
        app.update();
        assert_eq!(app.world().resource::<Finished>().0, [None]);

        // Destroy the old device so the next cluster must grow on the new one.
        open_renderer(&mut app);
        old.wgpu_device().destroy();
        app.world_mut().spawn(FruitParams::recipe(&apple));
        app.update();
        assert_eq!(app.world().resource::<Finished>().0, [None, None]);
    }
}
