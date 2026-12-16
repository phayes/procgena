//! Preparing groves ahead of time: generating every tree a grove can use,
//! and baking their impostors, before the grove is placed.

use std::sync::Arc;

use bevy::prelude::*;
use procgena_biome::{Ecotope, EcotopePreset};
use procgena_tree::TreeOptions;

use super::{GroveAsset, GroveSource};
use crate::spawn::{CacheState, SpawnSettings, TreeCache, TreeKey};

/// Every tree `ecotope` can place: each shape variant of each species,
/// in the order of the ordered tree entries. Pass them to your own loading
/// code, or use [`PrepareGrove`] to generate them.
pub fn grove_variants(ecotope: &Ecotope) -> Vec<Arc<TreeOptions>> {
    super::species(ecotope)
        .enumerate()
        .flat_map(|(i, (_, _, _, count))| {
            (0..count).map(move |slot| super::specimen(ecotope, i, slot).0)
        })
        .collect()
}

/// Generates every tree a grove can use, and bakes their impostors, without
/// placing any, for example behind a loading screen.
///
/// Spawn it on an entity of its own. [`GrovePreparing`] on the entity
/// tracks progress, and [`GroveReady`] is triggered on it when
/// everything is ready. A [`GroveParams`](super::GroveParams)
/// with the same Ecotope then finishes within a few frames, without
/// generating or baking anything. Groves sharing species share their trees,
/// so preparing one grove also speeds up others with the same species.
///
/// The trees stay cached while this entity exists. Despawn it, or remove
/// the component, once the groves using them have finished building
/// ([`GroveFinished`](super::GroveFinished)), so trees no grove
/// uses can be freed. Despawning it earlier, even in the frame a grove is
/// spawned, can free trees before the grove takes them, and they are then
/// generated again.
///
/// Changing the component, or the file it loads, prepares the new grove.
///
/// ```
/// use bevy::prelude::*;
/// use procgena_biome::EcotopePreset;
/// use procgena_tree_bevy::{
///     PrepareGrove, GroveFinished, GroveParams, GroveReady,
/// };
///
/// fn start_loading(mut commands: Commands) {
///     commands
///         .spawn(PrepareGrove::preset(EcotopePreset::pine_stand()))
///         .observe(|ready: On<GroveReady>, mut commands: Commands| {
///             let preparer = ready.entity;
///             let stand = EcotopePreset::pine_stand();
///             commands
///                 .spawn(GroveParams::preset(stand, Vec2::splat(200.0)))
///                 // The grove holds its own trees once it is built.
///                 .observe(move |_: On<GroveFinished>, mut commands: Commands| {
///                     commands.entity(preparer).despawn();
///                 });
///         });
/// }
/// ```
#[derive(Component, Debug, Clone, PartialEq)]
pub enum PrepareGrove {
    /// Prepare the tree entries and variant slots in this Ecotope.
    Ecotope(GroveSource),
    /// Bake one standalone specimen using its exact seed.
    Tree(Arc<TreeOptions>),
}

impl PrepareGrove {
    /// Prepares `ecotope`.
    pub fn new(ecotope: Ecotope) -> Self {
        Self::Ecotope(GroveSource::Options(Arc::new(ecotope)))
    }

    /// Prepares a preset's Ecotope.
    pub fn preset(preset: &EcotopePreset) -> Self {
        Self::new(preset.ecotope.clone())
    }
}

/// How far a [`PrepareGrove`] has got, as steps done out of the
/// total: one step per tree for generating it, and one more for baking its
/// impostor when impostors are on. The plugin adds it once the Ecotope is
/// known (a `.ecotope.yml` file must load first).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GrovePreparing {
    /// Steps finished, including trees whose settings were rejected.
    pub done: usize,
    /// Steps in all.
    pub total: usize,
}

impl GrovePreparing {
    /// The share of steps done, from 0 to 1. A grove without trees is 1.
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            self.done as f32 / self.total as f32
        }
    }

    /// Whether every step is done.
    pub fn is_ready(&self) -> bool {
        self.done >= self.total
    }
}

/// Triggered on a [`PrepareGrove`] entity when every tree of its
/// Ecotope is generated and every impostor baked. Triggered again after the
/// component changes, once the new Ecotope is ready.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroveReady {
    /// The [`PrepareGrove`] entity.
    pub entity: Entity,
}

/// The trees a [`PrepareGrove`] entity keeps cached, and the grove
/// they are for.
#[derive(Component)]
pub(crate) struct PreparedTrees {
    pub(crate) keys: Vec<TreeKey>,
    grove: Option<Ecotope>,
    /// Whether [`GroveReady`] was triggered for these trees.
    reported: bool,
}

/// Starts generating the trees of every [`PrepareGrove`] whose grove
/// is known and isn't the one it last prepared.
pub(crate) fn start_preparing(
    mut commands: Commands,
    groves: Query<(Entity, Ref<PrepareGrove>, Option<&PreparedTrees>)>,
    files: Res<Assets<GroveAsset>>,
    settings: Res<SpawnSettings>,
    mut cache: ResMut<TreeCache>,
) {
    for (entity, prepare, prepared) in &groves {
        let grove = match &*prepare {
            PrepareGrove::Tree(tree) => {
                if prepare.is_changed() || prepared.is_none() {
                    commands.entity(entity).insert(PreparedTrees {
                        keys: vec![cache.request(tree, &settings)],
                        grove: None,
                        reported: false,
                    });
                }
                continue;
            }
            PrepareGrove::Ecotope(GroveSource::Options(grove)) => &**grove,
            PrepareGrove::Ecotope(GroveSource::Asset(handle)) => match files.get(handle) {
                Some(file) => &file.0.ecotope,
                None => continue,
            },
        };
        if prepared.is_some_and(|p| p.grove.as_ref() == Some(grove)) {
            continue;
        }
        let keys = super::species(grove)
            .enumerate()
            .flat_map(|(i, (_, _, _, count))| {
                (0..count).map(move |slot| super::specimen(grove, i, slot))
            })
            .map(|(options, id)| cache.request_specimen(&options, id, &settings))
            .collect();
        commands.entity(entity).insert(PreparedTrees {
            keys,
            grove: Some(grove.clone()),
            reported: false,
        });
    }
}

/// Updates every [`PrepareGrove`]'s progress, and reports those that
/// are ready.
pub(crate) fn track_preparing(
    mut commands: Commands,
    mut groves: Query<(Entity, &mut PreparedTrees, Option<&mut GrovePreparing>)>,
    settings: Res<SpawnSettings>,
    cache: Res<TreeCache>,
) {
    for (entity, mut prepared, progress) in &mut groves {
        let steps = if settings.impostor.is_some() { 2 } else { 1 };
        let done = prepared
            .keys
            .iter()
            .map(|key| steps_done(*key, &settings, &cache))
            .sum();
        let now = GrovePreparing {
            done,
            total: prepared.keys.len() * steps,
        };
        match progress {
            Some(mut progress) => {
                progress.set_if_neq(now);
            }
            None => {
                commands.entity(entity).insert(now);
            }
        }
        if now.is_ready() && !prepared.reported {
            prepared.reported = true;
            commands.trigger(GroveReady { entity });
        }
    }
}

/// How many of a tree's preparation steps are done: generating it, and
/// baking its impostor when impostors are on. A rejected tree has nothing
/// left to do.
fn steps_done(key: TreeKey, settings: &SpawnSettings, cache: &TreeCache) -> usize {
    let ready = match cache.state(key) {
        CacheState::Pending => return 0,
        CacheState::Failed => false,
        CacheState::Ready(_) => true,
    };
    if settings.impostor.is_none() {
        return 1;
    }
    let baked = !ready || cache.impostor(key).is_some();
    1 + usize::from(baked)
}

/// Lets go of the trees of entities that lost their [`PrepareGrove`].
pub(crate) fn stop_preparing(mut commands: Commands, mut removed: RemovedComponents<PrepareGrove>) {
    for entity in removed.read() {
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<(PreparedTrees, GrovePreparing)>();
        }
    }
}
