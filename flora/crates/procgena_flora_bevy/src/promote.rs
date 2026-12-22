//! Give interactive copies a transform while retaining the same LOD chain.
use super::*;

/// Spawn with this component to promote one addressed copy of a ready
/// batch. The entity is parented to the batch and may then move on its own.
/// Despawn it or remove this component to return the copy to its original transform in the batch.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct PromotedFlora {
    pub batch: Entity,
    /// The copy's address. The promotion is refused if the batch lists its
    /// copies and this isn't among them. Copies on the GPU aren't checked:
    /// there, make sure that the batch draws the copy, or it shows twice.
    pub address: CopyAddress,
    /// Where the copy stands in the batch, which is where the entity starts.
    /// Only used if the batch's copies are on the GPU: a batch that lists its
    /// copies knows.
    pub transform: Affine3A,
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

        // Draw each promoted copy in its own entity.
        let mut hidden = Vec::new();
        for (&address, &entity) in new.into_iter().flatten() {
            let mut own = commands.entity(entity);
            let transform = match &batch.copies {
                FloraCopies::Listed(copies) => {
                    let copy = copies.iter().find(|(a, _)| *a == address);
                    copy.map(|&(_, transform)| transform)
                }
                FloraCopies::Placed { .. } => promoted.get(entity).ok().map(|(_, p)| p.transform),
            };
            let Some(transform) = transform else {
                own.remove::<(PromotedFlora, InstanceBatch)>();
                continue;
            };
            hidden.push(address);
            if batch.is_changed() || old.and_then(|m| m.get(&address)) != Some(&entity) {
                own.insert((
                    Transform::from_matrix(Mat4::from(transform)),
                    ChildOf(parent),
                ));
            }
            own.insert(InstanceBatch {
                slots: drawn.slots.clone(),
                copies: [InstancedCopy {
                    transform: Affine3A::IDENTITY,
                    ..instance(transform, &batch.options)
                }]
                .into(),
            });
        }

        // The batch draws the rest.
        drawn.copies = batch.drawn_copies(&hidden);
    }
    *previous = active;
}
