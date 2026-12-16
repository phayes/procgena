//! Give interactive copies a transform while retaining the same LOD chain.
use super::*;

/// Spawn with this component to promote one addressed copy of a ready
/// batch. The entity is parented to the batch and may then move on its own.
/// Despawn it or remove this component to return the copy to its original transform in the batch.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct PromotedFlora {
    pub batch: Entity,
    pub address: CopyAddress,
}

type Promotions = HashMap<Entity, HashMap<CopyAddress, Entity>>;

pub(super) fn sync(
    mut commands: Commands,
    mut batches: Query<(Entity, Ref<FloraBatch>, Option<&mut InstanceBatch>)>,
    promoted: Query<(Entity, &PromotedFlora)>,
    mut previous: Local<Promotions>,
    mut removed: RemovedComponents<PromotedFlora>,
) {
    for entity in removed.read() {
        if !promoted.contains(entity)
            && let Ok(mut e) = commands.get_entity(entity)
        {
            e.remove::<InstanceBatch>();
        }
    }
    if promoted.is_empty() && previous.is_empty() {
        return;
    }
    let mut active = Promotions::new();
    for (entity, p) in &promoted {
        let copies = active.entry(p.batch).or_default();
        if !batches.contains(p.batch) || copies.contains_key(&p.address) {
            warn!("Missing or duplicate flora promotion at {:?}", p.address);
            commands
                .entity(entity)
                .remove::<(PromotedFlora, InstanceBatch)>();
            continue;
        }
        copies.insert(p.address, entity);
    }
    for (parent, batch, drawn) in &mut batches {
        let old = previous.get(&parent);
        let new = active.get(&parent);
        if old.is_none() && new.is_none() {
            continue;
        }
        let Some(mut drawn) = drawn else {
            if let Some(new) = active.remove(&parent) {
                for &entity in new.values() {
                    commands.entity(entity).remove::<InstanceBatch>();
                }
            }
            continue;
        };
        if old == new && !drawn.is_changed() {
            continue;
        }
        let mut copies = Vec::new();
        for &(address, transform) in &batch.copies {
            let copy = instance(transform, &batch.options);
            let Some(&entity) = new.and_then(|m| m.get(&address)) else {
                copies.push(copy);
                continue;
            };
            let mut promoted = commands.entity(entity);
            if batch.is_changed() || old.and_then(|m| m.get(&address)) != Some(&entity) {
                promoted.insert((
                    Transform::from_matrix(Mat4::from(transform)),
                    ChildOf(parent),
                ));
            }
            promoted.insert(InstanceBatch {
                slots: drawn.slots.clone(),
                copies: [InstancedCopy {
                    transform: Affine3A::IDENTITY,
                    ..copy
                }]
                .into(),
            });
        }
        if let Some(new) = new {
            for (address, &entity) in new {
                if !batch.copies.iter().any(|(a, _)| a == address) {
                    commands
                        .entity(entity)
                        .remove::<(PromotedFlora, InstanceBatch)>();
                }
            }
        }
        drawn.copies = copies.into();
    }
    *previous = active;
}
