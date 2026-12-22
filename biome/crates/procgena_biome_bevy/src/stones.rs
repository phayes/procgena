//! Drawing an Ecotope's stones through GPU pools (feature `gpu`): each
//! stone class becomes one [`StonePool`] whose variants are the class's
//! shapes, generated on the GPU, and one [`PlacedStones`] that draws its
//! stones from the layer's buffer.

use std::ops::Range;

use bevy::prelude::*;
use procgena_core_bevy::instanced::PlacedBuffer;
use procgena_stone_bevy::{PlacedStones, StonePool};

/// One class of a drawn stone entry: the pool that draws its shapes, and
/// the stones of each variant in the layer's buffer, relative to this entity.
#[derive(Component, Debug, Clone)]
#[require(Transform, Visibility)]
pub(crate) struct PooledClass {
    pub(crate) pool: StonePool,
    pub(crate) source: PlacedBuffer,
    pub(crate) variants: Vec<(u32, Range<u32>)>,
}

/// The pool assets drawing the classes on screen, each kept while some
/// class with equal settings is drawn, so a redrawn layer reuses its
/// generated shapes.
#[derive(Resource, Default)]
pub(crate) struct ClassPools(Vec<(StonePool, Handle<StonePool>)>);

/// Gives each new [`PooledClass`] its pool asset, reusing an equal one, and
/// the [`PlacedStones`] that draw it. Forgets pools no class draws any
/// more. Does nothing until the stone plugin's pools are set up.
pub(crate) fn spawn_pooled_stones(
    mut commands: Commands,
    added: Query<(Entity, &PooledClass), Added<PooledClass>>,
    drawn: Query<&PooledClass>,
    mut removed: RemovedComponents<PooledClass>,
    assets: Option<ResMut<Assets<StonePool>>>,
    mut pools: ResMut<ClassPools>,
) {
    let Some(mut assets) = assets else {
        return;
    };

    // Each new class's pool and stones.
    for (entity, class) in &added {
        let handle = match pools.0.iter().find(|(pool, _)| *pool == class.pool) {
            Some((_, handle)) => handle.clone(),
            None => {
                let handle = assets.add(class.pool.clone());
                pools.0.push((class.pool.clone(), handle.clone()));
                handle
            }
        };
        commands.entity(entity).insert(PlacedStones {
            pool: handle,
            source: class.source.clone(),
            variants: class.variants.clone(),
        });
    }

    // Drop the pools no class on screen draws.
    if removed.read().count() > 0 {
        pools
            .0
            .retain(|(pool, _)| drawn.iter().any(|class| class.pool == *pool));
    }
}
