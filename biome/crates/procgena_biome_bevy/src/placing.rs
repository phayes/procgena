//! Placing an Ecotope in the background from a component, and redrawing
//! only the layers an edit changed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use procgena_biome::{
    Compute, Ecotope, EcotopeError, EcotopePlacement, GpuPlacement, Mask, PlacementArea,
    PlacementInput,
};
use procgena_core::{ChildKey, Ground};
use procgena_core_bevy::RenderCompute;

use crate::ground::{EcotopeGroundPatch, GroundPatch, ground_mesh};
use crate::{needs_copies, spawn_layer};

/// The plain grey of the ground under an Ecotope.
const GROUND_GREY: Color = Color::srgb(0.5, 0.5, 0.5);

/// Places and draws [`EcotopeParams`] entities. Add it once, with the
/// flora, stone, dead wood and mushroom plugins that draw the copies. For plant
/// layers, also install `procgena_plant_bevy::PlantPlugins`.
pub struct EcotopePlugin;

impl Plugin for EcotopePlugin {
    fn build(&self, app: &mut App) {
        RenderCompute::install(app);
        app.insert_resource(Rendered(app.get_sub_app(RenderApp).is_some()))
            .add_systems(
                Update,
                (
                    remove_ecotopes,
                    start_placing,
                    finish_placing,
                    finish_reading,
                )
                    .chain(),
            );
        #[cfg(feature = "gpu")]
        app.init_resource::<crate::stones::ClassPools>()
            .add_systems(
                Update,
                crate::stones::spawn_pooled_stones.after(finish_placing),
            );
    }
}

/// Whether the app renders. Ecotopes are then placed on the renderer's GPU
/// device, since it can't draw copies that another device holds.
#[derive(Resource)]
struct Rendered(bool);

/// Asks for an Ecotope to be placed over `area` of `ground` and drawn under
/// this entity, with [`EcotopePlugin`].
///
/// The Ecotope is placed in the background, and drawn as one
/// [`EcotopeLayer`](crate::EcotopeLayer) child per layer once that is done.
/// [`EcotopeFinished`] is triggered on the entity each time a placement ends.
/// Replace the component to change what is drawn: the Ecotope is placed
/// again, and only the layers whose copies may have moved are drawn
/// again. A layer is kept when its own settings and seed are unchanged and
/// every layer above it leaves the same footprints, over the same ground
/// (the same `Arc`), area and coverage. If a placement fails, the last
/// drawing stays.
///
/// Remove the component to remove the drawing and its [`EcotopeCopies`].
///
/// The entity's transform moves the whole drawing; copies stand at their
/// World positions when it is the identity.
#[derive(Component, Clone)]
#[require(Transform, Visibility)]
pub struct EcotopeParams {
    /// The Ecotope to place.
    pub ecotope: Arc<Ecotope>,
    /// The seed to place it with, such as its
    /// [`default_seed`](Ecotope::default_seed). It picks where copies stand
    /// and which specimen each draws.
    pub seed: u32,
    /// The project's base seed, which the shapes of the specimens come from.
    /// Pass [`DEFAULT_BASE_SEED`](procgena_core::DEFAULT_BASE_SEED) if it has
    /// none.
    pub base_seed: u32,
    /// The ground its copies stand on.
    pub ground: Arc<dyn Ground>,
    /// The stretch of ground it covers.
    pub area: PlacementArea,
    /// How much of the area it covers, from 0 to 1, or `None` for all of it.
    pub coverage: Option<Arc<dyn Mask>>,
    /// Also draw the ground under the Ecotope, in plain grey, as an
    /// [`EcotopeGroundPatch`] child; `None` draws only the copies. The patch
    /// is drawn after each placement.
    pub patch: Option<GroundPatch>,
    /// Also give the entity its copies as [`EcotopeCopies`], for games that
    /// need to know where they stand. They have to be read back from the GPU,
    /// so leave this off where nothing uses them.
    pub read_copies: bool,
}

impl EcotopeParams {
    /// Whether `other` asks for the same placement and drawing: an equal
    /// Ecotope and seeds, the same ground and coverage (`Arc`s), an equal
    /// area and an equal ground patch, with the copies read or not in both.
    fn same_as(&self, other: &EcotopeParams) -> bool {
        (Arc::ptr_eq(&self.ecotope, &other.ecotope) || self.ecotope == other.ecotope)
            && self.seed == other.seed
            && self.base_seed == other.base_seed
            && self.same_ground(other)
            && self.patch == other.patch
            && self.read_copies == other.read_copies
    }

    /// Whether `other` places over the same ground, area and coverage.
    fn same_ground(&self, other: &EcotopeParams) -> bool {
        Arc::ptr_eq(&self.ground, &other.ground)
            && self.area == other.area
            && match (&self.coverage, &other.coverage) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

/// The copies an [`EcotopeParams`] entity draws now, for games to read:
/// every copy's position, scale and kind, such as trunks for colliders or
/// crowns for leaf emitters.
///
/// [`EcotopePlugin`] inserts it when [`EcotopeParams::read_copies`] is on.
/// The copies are placed and drawn on the GPU, so they often arrive a few
/// frames after [`EcotopeFinished`]. Wait for them with an observer of
/// `On<Insert<EcotopeCopies>>`, or with `Changed<EcotopeCopies>`.
///
/// A new drawing removes the component until its own copies arrive. A failed
/// placement leaves it as it was. If the copies can't be read, a warning is
/// logged and the component stays away. It can't be changed in place: change
/// the [`EcotopeParams`] instead.
#[derive(Component, Debug, Clone)]
#[component(immutable)]
pub struct EcotopeCopies {
    placement: EcotopePlacement,
    area: PlacementArea,
}

impl EcotopeCopies {
    /// Every layer placed, highest priority first, with its copies.
    /// Positions are in metres from [`area`](Self::area)'s centre, with
    /// heights as the ground gives them; the entity's transform then moves
    /// them, so they are World positions when it is the identity.
    pub fn placement(&self) -> &EcotopePlacement {
        &self.placement
    }

    /// The stretch of ground the copies were placed over.
    pub fn area(&self) -> PlacementArea {
        self.area
    }
}

/// Present on an [`EcotopeParams`] entity while its Ecotope is being placed.
/// The copies' own assets may still be generating after it is removed.
#[derive(Component, Debug, Default)]
pub struct EcotopePlacing;

/// Triggered on an [`EcotopeParams`] entity when a placement ends.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct EcotopeFinished {
    /// The entity holding the [`EcotopeParams`].
    pub entity: Entity,
    /// What was placed and redrawn, or why the Ecotope could not be placed.
    /// After an error the previous drawing stays.
    pub result: Result<EcotopeSummary, EcotopeError>,
}

/// What one placement of an Ecotope gave.
#[derive(Debug, Clone, PartialEq)]
pub struct EcotopeSummary {
    /// Each layer, highest priority first.
    pub layers: Vec<LayerSummary>,
    /// How long placing took, not counting generating the copies' assets.
    pub place_time: Duration,
}

impl EcotopeSummary {
    /// The number of copies of every layer together.
    pub fn copies(&self) -> usize {
        self.layers.iter().map(|layer| layer.copies).sum()
    }
}

/// One layer of a placed Ecotope.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerSummary {
    /// The layer's key.
    pub key: ChildKey,
    /// The layer's priority.
    pub priority: u32,
    /// How many copies were placed. A cluster of mushrooms counts as one.
    pub copies: usize,
    /// Whether the layer was drawn again; `false` when the drawing from
    /// the previous placement was kept.
    pub redrawn: bool,
}

/// What a placement task gives: the placement, with its copies if some layer
/// needs them to be drawn, and how long it took.
type Placed = (
    Result<(GpuPlacement, Option<EcotopePlacement>), EcotopeError>,
    Duration,
);

/// The copies being read back for an entity's current drawing.
#[derive(Component)]
struct Reading(Task<Result<EcotopePlacement, EcotopeError>>);

/// The placement running for an entity, and what it was asked for.
#[derive(Component)]
struct Placing {
    params: EcotopeParams,
    task: Task<Placed>,
}

/// The settings and GPU context at the start of the last placement request.
/// The context is `None` for apps without a renderer.
#[derive(Component)]
struct Requested(EcotopeParams, Option<Compute>);

impl Requested {
    /// Checks whether the request still matches the current renderer.
    fn placed_for(&self, renderer: Option<&Compute>) -> bool {
        match (&self.1, renderer) {
            (None, None) => true,
            (Some(old), Some(new)) => old.is_same(new),
            _ => false,
        }
    }
}

/// What an entity draws now: its placement, what that was made from, and the
/// entity of each layer.
#[derive(Component)]
struct Drawn {
    params: EcotopeParams,
    placement: GpuPlacement,
    layers: Vec<(ChildKey, Entity)>,
    /// The ground patch's entity, if one is drawn.
    patch: Option<Entity>,
}

/// An Ecotope entity's params, the last placement started for it, what it
/// draws now, and whether a placement is running.
type PlacingState<'a> = (
    Entity,
    &'a EcotopeParams,
    Option<&'a Requested>,
    Option<&'a Drawn>,
    Has<Placing>,
);

/// An Ecotope entity with a placement running, its params, and what it
/// draws now.
type FinishingState<'a> = (
    Entity,
    &'a mut Placing,
    &'a EcotopeParams,
    Option<&'a Drawn>,
);

/// Removes the drawing, the copies and any unfinished work of entities whose
/// [`EcotopeParams`] were removed.
fn remove_ecotopes(
    mut commands: Commands,
    mut removed: RemovedComponents<EcotopeParams>,
    ecotopes: Query<Option<&Drawn>, Without<EcotopeParams>>,
) {
    for entity in removed.read() {
        let Ok(drawn) = ecotopes.get(entity) else {
            continue;
        };
        if let Some(drawn) = drawn {
            let layers = drawn.layers.iter().map(|(_, layer)| *layer);
            for child in layers.chain(drawn.patch) {
                commands.entity(child).try_despawn();
            }
        }
        commands.entity(entity).remove::<(
            Placing,
            EcotopePlacing,
            Requested,
            Reading,
            Drawn,
            EcotopeCopies,
        )>();
    }
}

/// Starts placing every Ecotope whose params differ from the last placement
/// started for it, or that was placed for a renderer since replaced. A
/// placement already running is let finish first, so an Ecotope edited every
/// frame still updates.
fn start_placing(
    mut commands: Commands,
    ecotopes: Query<PlacingState>,
    rendered: Res<Rendered>,
    compute: Option<Res<RenderCompute>>,
) {
    // Apps that render must wait for the renderer's GPU context.
    let renderer = compute.as_ref().map(|compute| &***compute);
    match renderer {
        Some(compute) => procgena_biome::set_placement_device(compute),
        None if rendered.0 => return,
        None => {}
    }

    for (entity, params, requested, drawn, placing) in &ecotopes {
        if placing || requested.is_some_and(|r| r.0.same_as(params) && r.placed_for(renderer)) {
            continue;
        }
        // Reuse what the drawing on screen placed, if it is over the same
        // ground, so an edit places again only what it can change.
        let previous = drawn
            .filter(|drawn| drawn.params.same_ground(params))
            .map(|drawn| drawn.placement.clone());
        let input = params.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let started = Instant::now();
            let request = PlacementInput {
                mask: input.coverage.as_deref(),
                ..PlacementInput::new(&*input.ground, input.area, input.seed)
                    .with_base_seed(input.base_seed)
            };
            let placed = input.ecotope.place_on_gpu(&request, previous.as_ref());

            // Wait for the copies only if some can't be drawn otherwise.
            let result = placed.and_then(|placement| {
                let needed = placement.layers().iter().any(needs_copies);
                let copies = needed.then(|| placement.read()).transpose()?;
                Ok((placement, copies))
            });
            (result, started.elapsed())
        });
        commands.entity(entity).insert((
            EcotopePlacing,
            Requested(params.clone(), renderer.cloned()),
            Placing {
                params: params.clone(),
                task,
            },
        ));
    }
}

/// Draws each finished placement, keeping the layers it leaves unchanged,
/// and triggers [`EcotopeFinished`].
fn finish_placing(
    mut commands: Commands,
    mut placing: Query<FinishingState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    compute: Option<Res<RenderCompute>>,
) {
    for (entity, mut p, current, drawn) in &mut placing {
        let Some((result, place_time)) = block_on(poll_once(&mut p.task)) else {
            continue;
        };
        let params = p.params.clone();
        commands.entity(entity).remove::<Placing>();

        // Retry if the settings changed or the renderer cannot use the result.
        let undrawable = match (&result, &compute) {
            (Ok((placement, _)), Some(compute)) => !placement.compute().is_same(compute),
            _ => false,
        };
        if undrawable || !params.same_as(current) {
            commands
                .entity(entity)
                .remove::<EcotopePlacing>()
                .remove::<Requested>();
            continue;
        }
        commands.entity(entity).remove::<EcotopePlacing>();
        let (placement, copies) = match result {
            Ok(placed) => placed,
            Err(error) => {
                commands.trigger(EcotopeFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
        };

        // Keep each layer that the previous drawing placed the same way;
        // draw the rest again.
        let old = drawn;
        let mut layers = Vec::with_capacity(placement.layers().len());
        let mut summaries = Vec::with_capacity(placement.layers().len());
        for index in 0..placement.layers().len() {
            let layer = &placement.layers()[index];
            let kept = old.and_then(|old| {
                unchanged(old, &params, &placement, index).then(|| {
                    old.layers
                        .iter()
                        .find(|(key, _)| key == layer.key())
                        .map(|(_, entity)| *entity)
                })?
            });
            let layer_entity = match kept {
                Some(kept) => kept,
                None => spawn_layer(&mut commands, entity, &placement, layer, copies.as_ref()),
            };
            layers.push((layer.key().clone(), layer_entity));
            summaries.push(LayerSummary {
                key: layer.key().clone(),
                priority: layer.settings().priority,
                copies: layer.len(),
                redrawn: kept.is_none(),
            });
        }

        // Remove the old layers that weren't kept.
        if let Some(old) = old {
            for (_, layer) in &old.layers {
                if !layers.iter().any(|(_, kept)| kept == layer) {
                    commands.entity(*layer).despawn();
                }
            }
        }
        // Draw the ground patch in its entity, made once and kept while a
        // patch is asked for.
        let mut patch = old.and_then(|old| old.patch);
        match &params.patch {
            Some(settings) => {
                let (min, max) = settings.rectangle(params.area);
                let mesh = ground_mesh(&*params.ground, min, max, settings.cell);
                let material = StandardMaterial {
                    base_color: GROUND_GREY,
                    perceptual_roughness: 0.95,
                    reflectance: 0.2,
                    ..default()
                };
                let target = *patch.get_or_insert_with(|| {
                    commands.spawn((EcotopeGroundPatch, ChildOf(entity))).id()
                });
                commands.entity(target).insert((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.add(material)),
                ));
            }
            None => {
                if let Some(old) = patch.take() {
                    commands.entity(old).despawn();
                }
            }
        }

        // Hand over the copies, or read them back if drawing didn't need them.
        let mut drawing = commands.entity(entity);
        drawing.remove::<Reading>();
        match copies.filter(|_| params.read_copies) {
            Some(copies) => {
                drawing.insert(EcotopeCopies {
                    placement: copies,
                    area: params.area,
                });
            }
            None => {
                drawing.remove::<EcotopeCopies>();
                if params.read_copies {
                    let placement = placement.clone();
                    let read = async move { placement.read() };
                    drawing.insert(Reading(AsyncComputeTaskPool::get().spawn(read)));
                }
            }
        }
        drawing.insert(Drawn {
            params,
            placement,
            layers,
            patch,
        });
        commands.trigger(EcotopeFinished {
            entity,
            result: Ok(EcotopeSummary {
                layers: summaries,
                place_time,
            }),
        });
    }
}

/// Hands over the copies of each drawing whose copies have been read back.
fn finish_reading(
    mut commands: Commands,
    mut reading: Query<(Entity, &mut Reading, &Drawn), With<EcotopeParams>>,
) {
    for (entity, mut task, drawn) in &mut reading {
        let Some(result) = block_on(poll_once(&mut task.0)) else {
            continue;
        };
        let mut drawing = commands.entity(entity);
        drawing.remove::<Reading>();
        match result {
            Ok(placement) => {
                drawing.insert(EcotopeCopies {
                    placement,
                    area: drawn.params.area,
                });
            }
            Err(error) => {
                warn!("procgena_biome_bevy: an Ecotope's copies can't be read: {error}");
            }
        }
    }
}

/// Whether the layer at `index` of `placement`, made from `params`, would
/// be drawn the same as the layer with its key in `old`: the settings it was
/// placed with (which include the size of each entry's pool) and its seeds
/// are equal, it is placed over the same ground, and the layers above it
/// leave the same footprints.
fn unchanged(old: &Drawn, params: &EcotopeParams, placement: &GpuPlacement, index: usize) -> bool {
    let layer = &placement.layers()[index];
    let key = layer.key();
    let old_placement = &old.placement;
    let Some(old_index) = old_placement.layers().iter().position(|l| l.key() == key) else {
        return false;
    };
    let old_layer = &old_placement.layers()[old_index];
    let above = &placement.layers()[..index];
    let old_above = &old_placement.layers()[..old_index];
    old.params.same_ground(params)
        && old_placement.compute().is_same(placement.compute())
        && old_layer.seed() == layer.seed()
        && old_layer.base_seed() == layer.base_seed()
        && old_layer.settings() == layer.settings()
        && above.len() == old_above.len()
        && above
            .iter()
            .zip(old_above)
            .all(|(new, old)| new.footprints() == old.footprints())
}

#[cfg(test)]
mod tests {
    use bevy::asset::AssetPlugin;
    use bevy::math::DVec2;
    use procgena_biome::EcotopeRecipe;
    use procgena_core::HeightGrid;
    use procgena_core::library::Library;

    use super::*;
    use crate::EcotopeLayer;

    /// A library of every kind an Ecotope names, with the built-in recipes
    /// of the assets folder only.
    fn library() -> Library {
        static LIBRARY: std::sync::LazyLock<Library> = std::sync::LazyLock::new(|| {
            let mut library = Library::new();
            procgena_biome::register(&mut library);
            library
                .load_assets(&procgena_core::library::assets_dir())
                .expect("the assets folder reads");
            library
        });
        LIBRARY.clone()
    }

    /// The placements finished so far.
    #[derive(Resource, Default)]
    struct Finished(Vec<Result<EcotopeSummary, EcotopeError>>);

    /// An app drawing the pine forest floor over a small patch of hills,
    /// with its ground, and its Ecotope entity.
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
        ))
        .add_plugins(EcotopePlugin)
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_resource::<Finished>()
        .add_observer(|finished: On<EcotopeFinished>, mut all: ResMut<Finished>| {
            all.0.push(finished.result.clone());
        });
        let ground: Arc<dyn Ground> = Arc::new(HeightGrid::from_fn(
            DVec2::splat(-12.0),
            DVec2::splat(12.0),
            0.5,
            crate::rolling_hills,
        ));
        let ecotope = library()
            .resolve::<EcotopeRecipe>("pine_forest_floor")
            .unwrap()
            .ecotope
            .clone();
        let entity = app
            .world_mut()
            .spawn(EcotopeParams {
                seed: ecotope.default_seed,
                base_seed: 0,
                ecotope: Arc::new(ecotope),
                ground,
                area: PlacementArea::new(DVec2::ZERO, Vec2::splat(20.0)),
                coverage: None,
                patch: Some(GroundPatch {
                    margin: 2.0,
                    cell: 0.5,
                }),
                read_copies: true,
            })
            .id();
        (app, entity)
    }

    /// The Ecotope entity's ground patch children.
    fn patches(app: &mut App, entity: Entity) -> Vec<Entity> {
        let world = app.world_mut();
        world
            .get::<Children>(entity)
            .map(|c| c.to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|child| world.get::<EcotopeGroundPatch>(*child).is_some())
            .collect()
    }

    /// Runs `app` until `count` placements have finished, and returns the
    /// last.
    fn finish(app: &mut App, count: usize) -> Result<EcotopeSummary, EcotopeError> {
        for _ in 0..10_000 {
            app.update();
            let finished = &app.world().resource::<Finished>().0;
            if finished.len() >= count {
                return finished[count - 1].clone();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the placement did not finish");
    }

    /// Each layer's key and entity, in child order.
    fn layers(app: &mut App, entity: Entity) -> Vec<(String, Entity)> {
        let world = app.world_mut();
        let children: Vec<Entity> = world
            .get::<Children>(entity)
            .map(|c| c.to_vec())
            .unwrap_or_default();
        let mut layers: Vec<(String, Entity)> = children
            .into_iter()
            .filter_map(|child| {
                let layer = world.get::<EcotopeLayer>(child)?;
                Some((layer.key.clone(), child))
            })
            .collect();
        layers.sort();
        layers
    }

    /// The Ecotope entity's params with `edit` applied to its Ecotope.
    fn edit(app: &mut App, entity: Entity, edit: impl FnOnce(&mut Ecotope)) {
        let world = app.world_mut();
        let mut params = world.get::<EcotopeParams>(entity).unwrap().clone();
        let mut ecotope = (*params.ecotope).clone();
        edit(&mut ecotope);
        params.ecotope = Arc::new(ecotope);
        world.entity_mut(entity).insert(params);
    }

    #[test]
    fn an_edit_redraws_only_the_layers_it_can_move() {
        // The first placement draws every layer.
        let (mut app, entity) = app();
        let first = finish(&mut app, 1).expect("the recipe places");
        assert!(first.layers.iter().all(|layer| layer.redrawn));
        assert!(first.copies() > 0);
        assert!(!app.world().entity(entity).contains::<EcotopePlacing>());
        let before = layers(&mut app, entity);
        assert_eq!(before.len(), 6);

        // Thinning the fly agarics redraws them and the undergrowth below,
        // which keeps out of their footprints, and nothing above.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("fly_agarics");
            ecotope
                .layers
                .get_mut(&key)
                .unwrap()
                .entries
                .values_mut()
                .next()
                .unwrap()
                .placement
                .density = 0.;
        });
        let second = finish(&mut app, 2).expect("the edit places");
        let redrawn: Vec<&str> = second
            .layers
            .iter()
            .filter(|layer| layer.redrawn)
            .map(|layer| layer.key.as_str())
            .collect();
        assert_eq!(redrawn, ["fly_agarics", "undergrowth"]);
        let after = layers(&mut app, entity);
        for ((key, old), (_, new)) in before.iter().zip(&after) {
            assert_eq!(old == new, !redrawn.contains(&key.as_str()), "{key}");
        }
        assert!(
            app.world().get_entity(before[1].1).is_err(),
            "old layer removed"
        );

        // Thinning the lowest layer, the undergrowth, redraws it alone.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("undergrowth");
            for entry in ecotope.layers.get_mut(&key).unwrap().entries.values_mut() {
                entry.placement.density *= 0.5;
            }
        });
        let third = finish(&mut app, 3).expect("the edit places");
        let redrawn: Vec<&str> = third
            .layers
            .iter()
            .filter(|layer| layer.redrawn)
            .map(|layer| layer.key.as_str())
            .collect();
        assert_eq!(redrawn, ["undergrowth"]);
        let after = layers(&mut app, entity);

        // An Ecotope that can't be placed keeps the last drawing.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("logs");
            ecotope.layers.get_mut(&key).unwrap().clearance = -1.0;
        });
        assert!(finish(&mut app, 4).is_err());
        assert_eq!(layers(&mut app, entity), after);
    }

    /// The placement drawn now by the Ecotope entity.
    fn drawn(app: &App, entity: Entity) -> GpuPlacement {
        app.world().get::<Drawn>(entity).unwrap().placement.clone()
    }

    /// The keys of the layers of `new` that still hold the same copies as
    /// `old`, not placed again.
    fn kept(old: &GpuPlacement, new: &GpuPlacement) -> Vec<String> {
        new.layers()
            .iter()
            .filter(|layer| {
                let old = old.layers().iter().find(|o| o.key() == layer.key());
                layer.buffer().is_some() && old.is_some_and(|o| o.buffer() == layer.buffer())
            })
            .map(|layer| layer.key().to_string())
            .collect()
    }

    /// Whether `placement` matches placing the entity's Ecotope afresh.
    fn matches_fresh(app: &App, entity: Entity, placement: &GpuPlacement) -> bool {
        let placement = placement.read().unwrap();
        let params = app.world().get::<EcotopeParams>(entity).unwrap();
        let input = PlacementInput::new(&*params.ground, params.area, params.seed);
        let fresh = params.ecotope.place(&input).unwrap();
        fresh.layers().len() == placement.layers().len()
            && fresh.layers().iter().zip(placement.layers()).all(|(a, b)| {
                a.key() == b.key()
                    && a.copies().len() == b.copies().len()
                    && a.footprints() == b.footprints()
            })
    }

    #[test]
    fn an_edit_places_again_only_the_layers_it_can_move() {
        let (mut app, entity) = app();
        finish(&mut app, 1).expect("the recipe places");
        let first = drawn(&app, entity);

        // Thinning the fly agarics keeps the placement of every layer
        // above them, and places them and the undergrowth again.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("fly_agarics");
            ecotope
                .layers
                .get_mut(&key)
                .unwrap()
                .entries
                .values_mut()
                .next()
                .unwrap()
                .placement
                .density = 0.;
        });
        finish(&mut app, 2).expect("the edit places");
        let second = drawn(&app, entity);
        assert_eq!(
            kept(&first, &second),
            ["pines", "boulders", "logs", "porcini"]
        );
        assert!(matches_fresh(&app, entity, &second));

        // Thinning the pines places everything again, and the result still
        // matches a fresh placement, though the stones and logs reuse their
        // shapes.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("pines");
            for entry in ecotope.layers.get_mut(&key).unwrap().entries.values_mut() {
                entry.placement.density *= 0.9;
            }
        });
        finish(&mut app, 3).expect("the edit places");
        let third = drawn(&app, entity);
        assert!(kept(&second, &third).is_empty());
        assert!(matches_fresh(&app, entity, &third));

        // A new seed places everything afresh.
        let world = app.world_mut();
        let mut params = world.get::<EcotopeParams>(entity).unwrap().clone();
        params.seed += 1;
        world.entity_mut(entity).insert(params);
        finish(&mut app, 4).expect("the new seed places");
        let fourth = drawn(&app, entity);
        assert!(kept(&third, &fourth).is_empty());
        assert!(matches_fresh(&app, entity, &fourth));
    }

    #[test]
    fn a_layer_is_redrawn_when_another_layer_enlarges_its_pool() {
        // Two layers of the same pine, over a layer of boulders.
        let (mut app, entity) = app();
        let recipe = r"
ecotope:
  layers:
    tall:
      algorithm: points
      priority: 900
      cell: 2
      entries:
        pines: { flora: tg_scots_pine, density: 0.2, variants: 2 }
    low:
      algorithm: points
      priority: 800
      cell: 2
      entries:
        young: { flora: tg_scots_pine, density: 0.2, size: [0.3, 0.5], variants: 2 }
    rocks:
      algorithm: points
      priority: 700
      cell: 2
      entries:
        boulders: { stone: boulder, density: 0.1, variants: 2 }
";
        let pines = library().read::<EcotopeRecipe>("pines", recipe).unwrap();
        edit(&mut app, entity, |ecotope| *ecotope = pines.ecotope);
        let first = finish(&mut app, 1).expect("the recipe places");
        assert_eq!(first.layers.len(), 3);

        // The lower pines ask for more variants, which the tall ones show
        // too. The boulders are left alone.
        edit(&mut app, entity, |ecotope| {
            let low = ChildKey::from_static("low");
            for entry in ecotope.layers.get_mut(&low).unwrap().entries.values_mut() {
                entry.placement.variants = 5;
            }
        });
        let second = finish(&mut app, 2).expect("the edit places");
        let redrawn = second.layers.iter().filter(|layer| layer.redrawn);
        let redrawn: Vec<&str> = redrawn.map(|layer| layer.key.as_str()).collect();
        assert_eq!(redrawn, ["tall", "low"]);
        assert!(matches_fresh(&app, entity, &drawn(&app, entity)));
    }

    /// What a game reads from one placement: each layer's key and copy
    /// count, and every tree's position.
    #[derive(Debug, Clone, PartialEq)]
    struct CopiesRead {
        layers: Vec<(String, usize)>,
        trees: Vec<Vec3>,
    }

    /// Reads `placement` as a game would.
    fn reading(placement: &EcotopePlacement) -> CopiesRead {
        let layers = placement
            .layers()
            .iter()
            .map(|layer| (layer.key().to_string(), layer.copies().len()))
            .collect();
        let trees = placement
            .layers()
            .iter()
            .flat_map(|layer| {
                layer
                    .copies()
                    .iter()
                    .filter(move |c| layer.asset(c).is_tree())
            })
            .map(|tree| tree.transform.translation.into())
            .collect();
        CopiesRead { layers, trees }
    }

    /// What a game's observer read from each [`EcotopeCopies`].
    #[derive(Resource, Default)]
    struct Read(Vec<CopiesRead>);

    /// Runs `app` until the copies that the Ecotope entity draws have been
    /// read back.
    fn finish_copies(app: &mut App, entity: Entity) {
        for _ in 0..10_000 {
            if app.world().get::<EcotopeCopies>(entity).is_some() {
                return;
            }
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the copies were not read");
    }

    #[test]
    fn games_read_every_copy_after_each_placement() {
        // A game system reads the copies whenever they arrive.
        let (mut app, entity) = app();
        app.init_resource::<Read>().add_observer(
            |inserted: On<Insert<EcotopeCopies>>,
             copies: Query<&EcotopeCopies>,
             mut read: ResMut<Read>| {
                let copies = copies.get(inserted.entity).unwrap();
                read.0.push(reading(copies.placement()));
            },
        );

        // What a fresh placement of the entity's params gives.
        let fresh = |app: &App| {
            let params = app.world().get::<EcotopeParams>(entity).unwrap();
            let input = PlacementInput::new(&*params.ground, params.area, params.seed);
            reading(&params.ecotope.place(&input).unwrap())
        };

        // The first placement hands over every copy, over its area.
        finish(&mut app, 1).expect("the recipe places");
        finish_copies(&mut app, entity);
        assert_eq!(app.world().resource::<Read>().0, [fresh(&app)]);
        assert!(!app.world().resource::<Read>().0[0].trees.is_empty());
        let area = app.world().get::<EcotopeParams>(entity).unwrap().area;
        assert_eq!(
            app.world().get::<EcotopeCopies>(entity).unwrap().area(),
            area
        );

        // An edit hands over the new copies.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("pines");
            for entry in ecotope.layers.get_mut(&key).unwrap().entries.values_mut() {
                entry.placement.density *= 0.5;
            }
        });
        finish(&mut app, 2).expect("the edit places");
        finish_copies(&mut app, entity);
        let read = &app.world().resource::<Read>().0;
        assert_eq!(read.len(), 2);
        assert_eq!(read[1], fresh(&app));
        assert!(read[1].trees.len() < read[0].trees.len(), "fewer pines");
        let last = read[1].clone();

        // A failed placement keeps the last copies.
        edit(&mut app, entity, |ecotope| {
            let key = ChildKey::from_static("logs");
            ecotope.layers.get_mut(&key).unwrap().clearance = -1.0;
        });
        assert!(finish(&mut app, 3).is_err());
        assert_eq!(app.world().resource::<Read>().0.len(), 2);
        let copies = app.world().get::<EcotopeCopies>(entity).unwrap();
        assert_eq!(reading(copies.placement()), last);

        // Without `read_copies` they go away.
        let world = app.world_mut();
        let mut params = world.get::<EcotopeParams>(entity).unwrap().clone();
        params.ecotope = world.get::<Drawn>(entity).unwrap().params.ecotope.clone();
        params.read_copies = false;
        world.entity_mut(entity).insert(params);
        finish(&mut app, 4).expect("the same Ecotope places");
        assert!(!app.world().entity(entity).contains::<EcotopeCopies>());
        assert!(!app.world().entity(entity).contains::<Reading>());
    }

    #[test]
    fn removing_the_params_removes_the_drawing_and_stops_its_work() {
        // Removed while the Ecotope is being placed.
        let (mut app, entity) = app();
        let params = app.world().get::<EcotopeParams>(entity).unwrap().clone();
        app.update();
        assert!(app.world().entity(entity).contains::<Placing>());
        app.world_mut().entity_mut(entity).remove::<EcotopeParams>();
        app.update();
        assert!(!app.world().entity(entity).contains::<Placing>());
        assert!(!app.world().entity(entity).contains::<EcotopePlacing>());

        // The same params draw it again, and are removed once it is drawn.
        app.world_mut().entity_mut(entity).insert(params.clone());
        finish(&mut app, 1).expect("the recipe places");
        finish_copies(&mut app, entity);
        assert!(!layers(&mut app, entity).is_empty());
        app.world_mut().entity_mut(entity).remove::<EcotopeParams>();
        app.update();
        assert!(layers(&mut app, entity).is_empty());
        assert!(patches(&mut app, entity).is_empty());
        assert!(!app.world().entity(entity).contains::<EcotopeCopies>());
        assert!(!app.world().entity(entity).contains::<Drawn>());

        // Copies that are read by the time an observer removes the params
        // aren't handed over.
        let world = app.world_mut();
        let placement = params.ecotope.place_on_gpu(
            &PlacementInput::new(&*params.ground, params.area, params.seed),
            None,
        );
        let placement = placement.unwrap();
        let copies = placement.read();
        world.entity_mut(entity).insert((
            Drawn {
                params,
                placement,
                layers: Vec::new(),
                patch: None,
            },
            Reading(AsyncComputeTaskPool::get().spawn(async move { copies })),
        ));
        for _ in 0..20 {
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!app.world().entity(entity).contains::<EcotopeCopies>());
    }

    #[test]
    fn the_ground_patch_is_drawn_in_plain_grey() {
        // The first placement draws the patch in one child.
        let (mut app, entity) = app();
        finish(&mut app, 1).expect("the recipe places");
        let drawn = patches(&mut app, entity);
        assert_eq!(drawn.len(), 1);
        let material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(drawn[0])
            .expect("the patch has a material")
            .clone();
        assert!(app.world().get::<Mesh3d>(drawn[0]).is_some());
        let colour = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(&material)
            .expect("the patch's material is added")
            .base_color;
        assert_eq!(colour, GROUND_GREY);

        // An edit that places the same copies draws it again in the same
        // entity.
        edit(&mut app, entity, |ecotope| ecotope.default_seed += 1);
        let second = finish(&mut app, 2).expect("the edit places");
        assert!(second.layers.iter().all(|layer| !layer.redrawn));
        assert_eq!(patches(&mut app, entity), drawn);

        // Without a patch, the ground is no longer drawn.
        let world = app.world_mut();
        let mut params = world.get::<EcotopeParams>(entity).unwrap().clone();
        params.patch = None;
        world.entity_mut(entity).insert(params);
        finish(&mut app, 3).expect("the same Ecotope places");
        app.update();
        assert!(patches(&mut app, entity).is_empty());
    }

    #[test]
    fn mushrooms_are_drawn_from_the_gpu_without_reading_them() {
        use procgena_mushroom_bevy::{MushroomParams, MushroomPlacedParams};
        let (mut app, entity) = app();
        // Put fly agarics and porcini in one layer to check that they draw together.
        let recipe = library()
            .resolve::<EcotopeRecipe>("pine_forest_floor")
            .unwrap();
        let mut ecotope = recipe.ecotope.clone();
        let [porcini, agarics, growth] =
            ["porcini", "fly_agarics", "growth"].map(ChildKey::from_static);
        let entry = ecotope.layers[&agarics].entries[&growth].clone();
        ecotope.layers.retain(|key, _| *key == porcini);
        let entries = &mut ecotope.layers.get_mut(&porcini).unwrap().entries;
        entries.insert(agarics, entry);
        assert_eq!(entries.len(), 2);
        let mut params = app.world_mut().get_mut::<EcotopeParams>(entity).unwrap();
        params.ecotope = Arc::new(ecotope);
        params.read_copies = false;
        finish(&mut app, 1).unwrap();

        // One entity draws all of a layer's mushrooms, from the layer's own
        // buffer.
        let placed = drawn(&app, entity);
        let grown: Vec<_> = placed.layers().iter().filter(|l| !l.is_empty()).collect();
        assert!(!grown.is_empty());
        assert!(!grown.iter().any(|layer| needs_copies(layer)));
        assert!(!app.world().entity(entity).contains::<Reading>());
        let world = app.world_mut();
        assert_eq!(world.query::<&MushroomParams>().iter(world).count(), 0);
        let mut query = world.query::<&MushroomPlacedParams>();
        let drawn: Vec<_> = query.iter(world).map(|p| p.layer.buffer()).collect();
        assert_eq!(drawn.len(), grown.len());
        for layer in grown {
            assert!(drawn.contains(&layer.buffer()));
        }
    }

    #[test]
    fn flora_batches_draw_every_copy_from_the_gpu() {
        use procgena_flora_bevy::{FloraBatch, FloraCopies};
        use std::collections::BTreeMap;
        let (mut app, entity) = app();
        let recipe: EcotopeRecipe = library()
            .read(
                "test",
                r#"
name: Flora
ecotope:
  default_seed: 4
  layers:
    shrubs:
      priority: 300
      algorithm: points
      placement_level: 0
      entries:
        bushes: {flora: tg_salal, density: 0.12, spacing: 1, radius: 0.3, variants: 2}
"#,
            )
            .unwrap();
        app.world_mut()
            .get_mut::<EcotopeParams>(entity)
            .unwrap()
            .ecotope = Arc::new(recipe.ecotope);
        finish(&mut app, 1).unwrap();
        finish_copies(&mut app, entity);
        let placed = drawn(&app, entity);
        let world = app.world_mut();
        let mut batches = world.query::<&FloraBatch>();

        // How many copies each specimen has.
        let layer = world
            .get::<EcotopeCopies>(entity)
            .unwrap()
            .placement()
            .get("shrubs")
            .unwrap();
        let mut expected = BTreeMap::new();
        for copy in layer.copies() {
            let seed = layer.specimen_seed(copy.variant);
            *expected.entry(seed).or_insert(0) += 1;
        }
        assert!(layer.copies().len() > 2);
        assert_eq!(expected.len(), 2);

        // One batch per specimen, which together draw each copy of the
        // layer's own buffer once.
        let mut actual = BTreeMap::new();
        let mut drawn = Vec::new();
        for batch in batches.iter(world) {
            let FloraCopies::Placed { source, copies } = &batch.copies else {
                panic!("the copies are listed on the CPU");
            };
            assert!(source.compute.is_same(placed.compute()));
            assert_eq!(Some(&source.buffer), placed.layers()[0].buffer());
            let seed = batch.specimen.seed();
            assert!(actual.insert(seed, copies.len()).is_none());
            drawn.extend(copies.clone());
        }
        assert_eq!(actual, expected);
        drawn.sort_unstable();
        assert!(drawn.into_iter().eq(0..layer.copies().len() as u32));
    }
}
