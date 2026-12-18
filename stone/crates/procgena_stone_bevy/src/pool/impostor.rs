//! Impostors for pooled rocks: each variant of a [`StonePool`] is baked into
//! an impostor from its game-level mesh and drawn as one quad when small on
//! screen, the last step of the drawing chain, as single rocks are.
//!
//! Reuse a cached impostor first. Otherwise copy the exact game range
//! that the pool draws, keeping the buffers alive until the copy finishes.

use std::collections::HashMap;

use bevy::asset::UntypedAssetId;
use bevy::prelude::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use procgena_core::chain::Step;
use procgena_core::content_hash;
use procgena_core_bevy::instanced::{InstancedPart, PartMesh};
use procgena_impostor_bevy::{
    BakePart, BakeSettings, ImpostorKey, ImpostorQuad, ImpostorRequest, Impostors,
};
use procgena_specimen::gpu::Compute;

use super::{PoolDefinitions, StonePool};
use crate::material::{StoneMaterial, bake_copy};
use crate::mesh::stone_mesh;
use crate::spawn::SpawnSettings;

/// Where each variant of each defined pool stands on its way to an
/// impostor, by pool and the [`PoolDefinition`](super::PoolDefinition)
/// version it was started for.
#[derive(Resource, Default)]
pub(crate) struct PoolImpostors(HashMap<AssetId<StonePool>, (u64, Vec<VariantImpostor>)>);

/// One pool variant on its way to an impostor.
enum VariantImpostor {
    /// Its batch has yet to finish all retries.
    Waiting(ImpostorKey),
    /// Only a cache miss needs a copy for the Bevy bake asset.
    Building(ImpostorKey, Task<Result<Mesh, String>>),
    /// A shared bake is pending or already cached.
    Baking(ImpostorKey),
    /// Its impostor is drawn as the slot's last level, or it has none.
    Done,
}

/// Starts, follows and finishes the impostor of every variant of every
/// defined pool, and gives each finished one's slot an impostor level.
/// Does nothing without impostor bake settings in the stone plugin's
/// settings.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
pub(crate) fn bake_pool_impostors(
    mut commands: Commands,
    settings: Res<SpawnSettings>,
    mut definitions: ResMut<PoolDefinitions>,
    mut state: ResMut<PoolImpostors>,
    device: Option<Res<RenderDevice>>,
    queue: Option<Res<RenderQueue>>,
    impostors: Option<ResMut<Impostors>>,
    quad: Option<Res<ImpostorQuad>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StoneMaterial>>,
    library: Option<Res<procgena_texture_bevy::AssetLibrary>>,
) {
    let (Some(bake), Some(mut impostors), Some(quad)) = (settings.impostor, impostors, quad) else {
        return;
    };

    // Forget pools that are gone or were defined again.
    state.0.retain(|id, (version, _)| {
        definitions
            .pools
            .get(id)
            .is_some_and(|definition| definition.version == *version)
    });

    // Start building each new pool's variants.
    let ids: Vec<AssetId<StonePool>> = definitions.pools.keys().copied().collect();
    for id in &ids {
        let definition = &definitions.pools[id];
        if state.0.contains_key(id) {
            continue;
        }
        let textures = settings.textures.then(|| {
            procgena_texture_bevy::painted_fingerprint(
                library.as_deref(),
                definition.pool.options.texture_names(),
            )
        });
        let variants = (0..definition.pool.variants)
            .map(|variant| {
                let slot = &definition.slots[variant as usize];
                let key = variant_key(&definition.pool, slot.specimen, bake, textures);
                if impostors.material(key).is_some() {
                    return VariantImpostor::Baking(key);
                }
                VariantImpostor::Waiting(key)
            })
            .collect();
        state.0.insert(*id, (definition.version, variants));
    }

    // Move each variant along, and give finished ones their impostor level.
    for (id, (_, variants)) in &mut state.0 {
        for (variant, step) in variants.iter_mut().enumerate() {
            if let VariantImpostor::Waiting(key) = step {
                if impostors.material(*key).is_some() {
                    *step = VariantImpostor::Baking(*key);
                } else {
                    let (Some(device), Some(queue)) = (device.as_ref(), queue.as_ref()) else {
                        continue;
                    };
                    let Some(surfaces) = definitions.pools[id].game_surfaces.get() else {
                        continue;
                    };
                    let Some(surface) = surfaces[variant]
                        .clone()
                        .filter(|s| s.status.index_count != 0)
                    else {
                        *step = VariantImpostor::Done;
                        continue;
                    };
                    let gpu = Compute::new(device.wgpu_device(), queue);
                    let task = AsyncComputeTaskPool::get()
                        .spawn(async move { surface.read(&gpu).map(|mesh| stone_mesh(&mesh)) });
                    *step = VariantImpostor::Building(*key, task);
                }
            }
            if let VariantImpostor::Building(key, task) = step {
                let Some(built) = block_on(poll_once(task)) else {
                    continue;
                };
                let mesh = match built {
                    Ok(mesh) => mesh,
                    Err(error) => {
                        warn!("stone impostor readback failed: {error}");
                        *step = VariantImpostor::Done;
                        continue;
                    }
                };
                let slot = &definitions.pools[id].slots[variant];
                let key = *key;
                impostors.request(&mut commands, key, || {
                    let source = slot.parts[0].material.clone().typed::<StoneMaterial>();
                    bake_request(key, meshes.add(mesh), &source, &mut materials)
                });
                *step = VariantImpostor::Baking(key);
            }
            let VariantImpostor::Baking(key) = step else {
                continue;
            };
            let Some(material) = impostors.material(*key).cloned() else {
                continue;
            };

            // The baked impostor becomes the slot's last step, and the lower
            // mesh now ends where it takes over.
            let definition = definitions.pools.get_mut(id).expect("retained pool");
            let mut slots = definition.slots.to_vec();
            slots[variant].parts.push(InstancedPart {
                step: Step::Impostor,
                mesh: PartMesh::Mesh(quad.0.clone()),
                material: material.untyped(),
            });
            slots[variant].impostor = true;
            definition.slots = slots.into();
            *step = VariantImpostor::Done;
        }
    }
}

/// The impostor key of a pool variant: its specimen, baked with `bake` from
/// `pool`'s game level, with the fingerprint of its painted textures
/// (`textures`, `None` when drawn without textures), the shaders that
/// make and draw it, and the crate's impostor revision.
fn variant_key(
    pool: &StonePool,
    specimen: procgena_core::SpecimenId,
    bake: BakeSettings,
    textures: Option<[u8; 8]>,
) -> ImpostorKey {
    let game_level = content_hash(&pool.options.mesh.game_level).to_le_bytes();
    // The variant is built from the pool's settings and the specimen's
    // seed, through the pool's own GPU meshing path.
    ImpostorKey::specimen(
        specimen.pool,
        specimen.seed(),
        bake,
        &[
            b"pool",
            &game_level,
            &crate::impostor::textures_part(textures),
            &procgena_texture_bevy::painter_fingerprint(),
            &*crate::impostor::BAKE_SHADERS,
            &*crate::impostor::GENERATOR_SHADERS,
            &crate::impostor::IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// The bake request for a pool variant: `mesh` with bake copies of the
/// pool's material `source`, waiting for its textures.
fn bake_request(
    key: ImpostorKey,
    mesh: Handle<Mesh>,
    source: &Handle<StoneMaterial>,
    materials: &mut Assets<StoneMaterial>,
) -> ImpostorRequest {
    let mut parts = Vec::new();
    let mut wait_for: Vec<UntypedAssetId> = Vec::new();
    if let Some(source) = materials.get(source).cloned() {
        let extension = &source.extension;
        wait_for.extend(
            [&extension.color, &extension.normal, &extension.orh]
                .into_iter()
                .flatten()
                .map(|t| t.id().untyped()),
        );
        parts.push(BakePart::new(mesh, |output| {
            materials.add(bake_copy(&source, output))
        }));
    }
    ImpostorRequest {
        key,
        parts,
        wait_for,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_stone::{Mesher, Stone, StoneOptions};

    #[test]
    fn bake_uses_the_placed_game_surface_in_pool_units() {
        let mut pool = StonePool::new(StoneOptions::default(), 2);
        pool.options.scale = 4.0;
        pool.stretch_jitter = 0.25;
        pool.options.mesh.game_level.resolution = 24;
        pool.options.mesh.mesher = Mesher::DualContouring;
        pool.options.placement.settle = true;

        use procgena_stone::gpu::{GpuStoneGenerator, GpuStoneRequest, GpuStoneStatus};
        let gpu = Compute::headless().unwrap();
        let generator = gpu.pipeline(GpuStoneGenerator::new);
        let mut encoder = gpu.device().create_command_encoder(&Default::default());
        let batch = generator
            .encode(
                gpu.device(),
                &mut encoder,
                &[GpuStoneRequest::new(pool.variant_options(1), 24)],
            )
            .unwrap();
        let status = GpuStoneStatus::decode(&gpu.read(encoder, &[&batch.status]).unwrap()[0])[0];
        let baked = stone_mesh(
            &batch.ranges[0]
                .read_mesh(&gpu, &batch.vertices, &batch.indices, status)
                .unwrap(),
        );
        let mut options = pool.variant_options(1);
        options.scale = 1.0;
        let reference = Stone::new(options).unwrap();
        let game = reference.mesh();
        assert!(!game.indices.is_empty());
        for (attribute, expected) in [
            (Mesh::ATTRIBUTE_POSITION, &game.positions),
            (Mesh::ATTRIBUTE_NORMAL, &game.normals),
        ] {
            assert_eq!(
                baked.attribute(attribute).unwrap().as_float3().unwrap(),
                expected.as_slice()
            );
        }
        assert!(
            baked
                .indices()
                .unwrap()
                .iter()
                .eq(game.indices.iter().map(|&i| i as usize))
        );
    }
}
