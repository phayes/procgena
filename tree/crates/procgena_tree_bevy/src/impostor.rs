//! Tree impostors: each generated tree is baked into an impostor (see
//! [`procgena_impostor_bevy`]) from its game-level mesh, and drawn as one quad
//! when it is small on screen, the last step of the shared drawing chain.

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::asset::UntypedAssetId;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use procgena_core::chain::{DistanceChain, Step};
use procgena_core::{ContentHasher, PoolId, SpecimenId};
use procgena_core_bevy::LodQuality;
use procgena_impostor_bevy::{
    BakePart, BakeSettings, FileFingerprint, FileFingerprints, Impostor, ImpostorKey,
    ImpostorMaterial, ImpostorQuad, ImpostorRequest, Impostors, ViewCoverage, frame_size_for,
    shader_fingerprint,
};
use procgena_texture_bevy::AssetLibrary;

use crate::Wind;
use crate::clusters::TreeClusters;
use crate::fruit_impostor::{
    FruitImpostor, FruitImpostorMaterial, fruit_impostor_material, fruit_key, fruit_request,
};
use crate::material::{LeafTextures, TreeMaterial, WindUniform, bake_copy};
use crate::spawn::{
    CacheState, Generated, RangedSize, SingleTree, SingleTreeClusters, SpawnSettings, TreeCache,
    TreeGenerating, TreeKey, TreePart, TreePartKind, TreeWindPhase, chain_ranges, part_range,
    spawn_clusters,
};

/// How trees' impostors are baked unless told otherwise: 8 × 8 views
/// covering viewers from straight above down to 45° below level, each large
/// enough for the biggest size on screen the shared [`DistanceChain`] shows
/// an impostor at (256 pixels with the default chain), with a material
/// texture so each is lit with its own roughness, reflectance, metallic and
/// occlusion. Looking up a hillside of up to about 40° at a tree is
/// covered; from further below, the tree shows its view from 45° below.
/// Set it on [`TreePlugin::impostor`](crate::TreePlugin::impostor).
///
/// Each distinct tree is baked once, from its game-level mesh with its fruit
/// and flowers, in the background the first time it is generated; until
/// then its lower mesh is drawn until the tree is culled. Impostors cast no
/// shadows. To keep bakes between runs, or ship them, add
/// [`ImpostorPlugin`](procgena_impostor_bevy::ImpostorPlugin) yourself with a
/// cache folder before [`TreePlugin`](crate::TreePlugin).
pub fn default_tree_impostor() -> BakeSettings {
    let frame = frame_size_for(DistanceChain::DEFAULT.largest_impostor_size());
    BakeSettings::new(8, frame)
        .with_coverage(ViewCoverage::from_lowest_elevation(-45.0))
        .with_material()
}

/// The revision of this crate's CPU code that shapes trees, their fruit
/// and their impostors, in every tree and fruit impostor key. Raise it
/// whenever a change to that code changes how an impostor looks, so that
/// impostors saved before are baked again.
pub(crate) const IMPOSTOR_REVISION: u32 = 1;

/// The fingerprint of the shaders trees' bake copies draw with, for their
/// impostor keys and their fruit's.
pub(crate) static BAKE_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    shader_fingerprint(&[
        include_str!("shaders/tree.wesl"),
        include_str!("shaders/tree_prepass.wesl"),
        include_str!("shaders/tree_wind.wesl"),
        include_str!("shaders/tree_wind_phase.wesl"),
        procgena_tree::WIND_WESL,
    ])
});

/// A tree's impostor, once baked, with the quad and material that draw it,
/// and the impostors of its fruit and flower clusters.
#[derive(Clone, Debug)]
pub(crate) struct TreeImpostorAssets {
    pub(crate) impostor: Impostor,
    pub(crate) quad: Handle<Mesh>,
    pub(crate) material: Handle<ImpostorMaterial>,
    /// Each cluster specimen's impostor, by specimen; empty when cluster
    /// impostors are off.
    pub(crate) clusters: HashMap<SpecimenId, FruitImpostor>,
}

/// One shared [`FruitImpostorMaterial`] per baked cluster impostor.
#[derive(Resource, Default)]
pub(crate) struct FruitImpostorMaterials(HashMap<ImpostorKey, Handle<FruitImpostorMaterial>>);

/// On a tree entity once its impostor part is spawned.
#[derive(Component, Debug, Default)]
pub(crate) struct ImpostorShown;

/// Asks the shared impostor cache for the impostor of every generated tree
/// that has none yet, and for its clusters' impostors, and keeps them once
/// all of them are baked.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
pub(crate) fn request_impostors(
    mut commands: Commands,
    settings: Res<SpawnSettings>,
    wind: Res<Wind>,
    quad: Res<ImpostorQuad>,
    library: Option<Res<AssetLibrary>>,
    mut impostors: ResMut<Impostors>,
    mut cache: ResMut<TreeCache>,
    mut materials: ResMut<Assets<TreeMaterial>>,
    mut fruit_materials: ResMut<Assets<FruitImpostorMaterial>>,
    mut shared: ResMut<FruitImpostorMaterials>,
    mut card_files: ResMut<FileFingerprints>,
    asset_server: Res<AssetServer>,
) {
    let Some(bake) = settings.impostor else {
        return;
    };
    card_files.poll();
    for (key, generated) in cache.ready_without_impostor() {
        // With textures on, the tree waits for its leaf card files to be
        // read.
        let cards = if settings.textures {
            let paths = LeafTextures::paths(
                &settings.card_root,
                &generated.leaf_kind,
                settings.card_compression,
            );
            match card_files.get(&paths, &asset_server) {
                Some(fingerprint) => Some(fingerprint),
                None => continue,
            }
        } else {
            None
        };

        // The clusters' impostors, each baked once however many trees
        // grow it.
        let mut clusters = HashMap::new();
        let mut waiting = false;
        if let Some(fruit) = settings.fruit_impostor {
            for part in &generated.clusters {
                for (slot, specimen) in part.specimens.iter().enumerate() {
                    // A specimen with an empty game-level mesh, or whose
                    // material is gone, keeps its lower mesh.
                    let bakeable = specimen.levels[Step::Game.index()].is_some()
                        && materials.contains(&part.material);
                    if !bakeable {
                        continue;
                    }
                    let fruit_key = fruit_key(specimen.id, part.part, fruit, specimen.detail);
                    let ready = impostors
                        .request(&mut commands, fruit_key, || {
                            fruit_request(fruit_key, part, slot, &mut materials)
                                .expect("the specimen was checked to have a game-level mesh")
                        })
                        .cloned();
                    let Some(ready) = ready else {
                        waiting = true;
                        continue;
                    };
                    let material = shared
                        .0
                        .entry(fruit_key)
                        .or_insert_with(|| {
                            fruit_materials
                                .add(fruit_impostor_material(&ready, WindUniform::from(wind.0)))
                        })
                        .clone();
                    clusters.insert(specimen.id, FruitImpostor { material });
                }
            }
        }
        let painted = painted_fingerprint(&generated, library.as_deref(), &settings);
        let impostor_key = tree_key(
            (key.settings(), key.seed()),
            bake,
            key.detail(),
            cards,
            painted,
            &cluster_specimens(&generated.clusters),
        );
        let ready = impostors
            .request(&mut commands, impostor_key, || {
                tree_request(impostor_key, &generated, &mut materials)
            })
            .cloned();
        let (Some(ready), Some(material)) = (ready, impostors.material(impostor_key)) else {
            continue;
        };
        if waiting {
            continue;
        }
        let assets = TreeImpostorAssets {
            impostor: ready,
            quad: quad.0.clone(),
            material: material.clone(),
            clusters,
        };
        cache.impostor_ready(key, assets);
    }
}

/// The settings and seed of each fruit and flower specimen a tree draws, one
/// list per kind of cluster it grows, in slot order.
fn cluster_specimens(clusters: &[TreeClusters]) -> Vec<Vec<(PoolId, u32)>> {
    clusters
        .iter()
        .map(|clusters| {
            clusters
                .specimens
                .iter()
                .map(|s| (s.id.pool, s.id.seed()))
                .collect()
        })
        .collect()
}

/// The fingerprint of the textures painted on `generated`'s bark, as
/// `library` resolves them, for [`tree_key`]; a fixed marker when
/// `settings` draws without textures. With no library, every texture counts
/// as missing, as it does when painting.
fn painted_fingerprint(
    generated: &Generated,
    library: Option<&AssetLibrary>,
    settings: &SpawnSettings,
) -> [u8; 8] {
    if !settings.textures {
        return procgena_texture_bevy::UNTEXTURED_KEY_PART;
    }
    procgena_texture_bevy::painted_fingerprint(library, [generated.bark_kind.as_str()])
}

/// The impostor key of a tree grown from settings `tree` (their kind and
/// content hash, and the seed it grows from), baked with `bake` from its
/// game level (whose hash, with its fruit's, is `detail`), with leaf cards
/// whose files hold `cards` (`None` when drawn without textures), its
/// painted bark (`painted`, see [`painted_fingerprint`]), its bake shaders
/// and [`IMPOSTOR_REVISION`]. `clusters` names the settings and seed of each
/// fruit and flower cluster it grows (see [`cluster_specimens`]): the tree's
/// settings hash leaves out their seeds and number of slots, and the bake
/// shows them.
fn tree_key(
    tree: (PoolId, u32),
    bake: BakeSettings,
    detail: u64,
    cards: Option<FileFingerprint>,
    painted: [u8; 8],
    clusters: &[Vec<(PoolId, u32)>],
) -> ImpostorKey {
    let mut fruit = ContentHasher::new();
    fruit.write_usize(clusters.len());
    for specimens in clusters {
        fruit.write_usize(specimens.len());
        for (settings, seed) in specimens {
            fruit.write(settings);
            fruit.write_u32(*seed);
        }
    }
    let fruit = fruit.finish().to_le_bytes();
    ImpostorKey::specimen(
        tree.0,
        tree.1,
        bake,
        &[
            &detail.to_le_bytes(),
            &FileFingerprint::key_part(cards),
            &painted,
            &procgena_texture_bevy::painter_fingerprint(),
            &fruit,
            &*BAKE_SHADERS,
            &IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// The impostor request for the tree `generated` under impostor key `key`:
/// its game-level parts and clusters with still bake copies of their
/// materials, waiting for those materials' textures.
fn tree_request(
    key: ImpostorKey,
    generated: &Generated,
    materials: &mut Assets<TreeMaterial>,
) -> ImpostorRequest {
    let mut parts = Vec::new();
    let mut wait_for: Vec<UntypedAssetId> = Vec::new();
    let baked_parts = generated
        .parts()
        .filter(|(step, ..)| *step == Step::Game)
        .map(|(_, _, mesh, material)| (&mesh.mesh, material));
    let clusters = generated
        .baked_clusters
        .iter()
        .map(|(mesh, material)| (mesh, material));
    for (mesh, material) in baked_parts.chain(clusters) {
        let Some(source) = materials.get(material).cloned() else {
            continue;
        };
        let base = &source.base;
        wait_for.extend(
            [
                &base.base_color_texture,
                &base.normal_map_texture,
                &base.metallic_roughness_texture,
                &base.occlusion_texture,
            ]
            .into_iter()
            .flatten()
            .map(|t| t.id().untyped()),
        );
        parts.push(BakePart::new(mesh.clone(), |output| {
            materials.add(bake_copy(&source, output))
        }));
    }

    ImpostorRequest {
        key,
        parts,
        wait_for,
    }
}

/// Gives every finished tree whose impostor is ready an impostor part, and
/// ends its lower mesh where the impostor takes over.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "one Bevy system"
)]
pub(crate) fn show_impostors(
    mut commands: Commands,
    settings: Res<SpawnSettings>,
    quality: Res<LodQuality>,
    cache: Res<TreeCache>,
    quad: Res<ImpostorQuad>,
    trees: Query<
        (Entity, &TreeKey, Option<&Children>, Option<&TreeWindPhase>),
        (Without<TreeGenerating>, Without<ImpostorShown>),
    >,
    transforms: TransformHelper,
    parts: Query<&TreePart>,
) {
    if settings.impostor.is_none() {
        return;
    }
    for (tree, key, children, phase) in &trees {
        let (CacheState::Ready(generated), Some(assets)) =
            (cache.state(*key), cache.impostor(*key))
        else {
            continue;
        };
        let transform = transforms.compute_global_transform(tree).ok();
        let copy = SingleTree::new(generated, transform, phase);
        let ranges = chain_ranges(copy.size, quality.0);

        // Every mesh step takes its bands with the impostor as the last
        // step: the lower mesh now fades out where the impostor fades in.
        // Clusters are rebuilt to stop where the impostor fades in.
        for child in children.into_iter().flatten() {
            let Ok(part) = parts.get(*child) else {
                continue;
            };
            match part.kind {
                TreePartKind::Trellis => {}
                TreePartKind::Clusters => commands.entity(*child).despawn(),
                _ => {
                    if let Some(range) = part_range(&ranges[part.step.index()]) {
                        commands.entity(*child).insert(range);
                    }
                }
            }
        }
        let clusters = SingleTreeClusters {
            specimen: key.specimen_id(),
            impostor: Some(assets),
            copy,
        };
        spawn_clusters(&mut commands, tree, generated, &settings, clusters);
        let mut impostor = commands.spawn((
            TreePart {
                step: Step::Impostor,
                kind: TreePartKind::Impostor,
            },
            assets.impostor.bundle(&quad, assets.material.clone()),
            NotShadowCaster,
            ChildOf(tree),
        ));
        if let Some(range) = part_range(&ranges[Step::Impostor.index()]) {
            impostor.insert(range);
        }
        commands
            .entity(tree)
            .insert((ImpostorShown, RangedSize(copy.size)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fruit_impostor::default_fruit_impostor;

    /// Both default bakes are large enough for the biggest size on screen
    /// the shared chain shows an impostor at, at any quality.
    #[test]
    fn the_default_bakes_fit_the_largest_impostor_on_screen() {
        let largest = DistanceChain::DEFAULT.largest_impostor_size();
        for bake in [default_tree_impostor(), default_fruit_impostor()] {
            assert_eq!(bake.frame_size, 256);
            assert!(
                bake.frame_size as f32
                    >= largest * procgena_impostor_bevy::REFERENCE_SCREEN_HEIGHT as f32
            );
        }
    }

    /// The fruit a tree grows is part of its impostor's key: their number
    /// of slots and their seeds leave the tree's own settings hash alone,
    /// but the bake shows them. So are the game level's detail, the leaf
    /// cards and the painted textures.
    #[test]
    fn the_fruit_a_tree_grows_changes_its_impostor_key() {
        let bake = default_tree_impostor();
        let plain = *b"plain   ";
        let apple = crate::test_library::tree_recipe("apple").tree.clone();
        let clusters = |options: &procgena_tree::TreeOptions| -> Vec<Vec<(PoolId, u32)>> {
            let tree = procgena_tree::Tree::new(options.clone()).unwrap();
            let skeleton = tree.skeleton();
            let (_, slots) = skeleton.clusters(procgena_tree::ClusterPart::Fruit);
            let ids = slots.iter().filter_map(|fruit| fruit.id());
            vec![ids.map(|id| (id.pool, id.seed())).collect()]
        };
        let key = |options: &procgena_tree::TreeOptions| {
            let tree = (options.pool_id(), options.default_seed as u32);
            tree_key(tree, bake, 0, None, plain, &clusters(options))
        };

        let mut more_slots = apple.clone();
        more_slots.fruit.as_mut().unwrap().default_slots += 1;
        let mut other_seed = apple.clone();
        other_seed
            .fruit
            .as_mut()
            .unwrap()
            .fruit
            .settings_mut()
            .default_seed += 1;
        for other in [&more_slots, &other_seed] {
            assert_eq!(apple.pool_id(), other.pool_id());
            assert_ne!(key(&apple), key(other));
        }
        assert_eq!(key(&apple), key(&apple.clone()));

        let bare = (apple.pool_id(), 0);
        let cards = Some(FileFingerprint::Read(*b"cards   "));
        assert_ne!(
            tree_key(bare, bake, 0, None, plain, &[]),
            tree_key(bare, bake, 0, None, plain, &[Vec::new()]),
            "a tree without clusters differs from one whose clusters have no slots"
        );
        assert_ne!(
            tree_key(bare, bake, 0, None, plain, &[]),
            tree_key(bare, bake, 1, None, plain, &[]),
            "a different game level bakes differently"
        );
        assert_ne!(
            tree_key(bare, bake, 0, None, plain, &[]),
            tree_key(bare, bake, 0, None, *b"painted ", &[]),
            "differently painted bark bakes differently"
        );
        assert_ne!(
            tree_key(bare, bake, 0, None, plain, &[]),
            tree_key(bare, bake, 0, cards, plain, &[]),
            "leaf cards bake differently from plain leaves"
        );
    }

    /// A tree's key is made from its settings and the seed it grows from,
    /// and nothing else: the specimen id its seed came from isn't in it.
    /// Another seed or setting gives another key.
    #[test]
    fn a_tree_key_is_its_settings_and_seed() {
        let bake = default_tree_impostor();
        let plain = *b"plain   ";
        let apple = crate::test_library::tree_recipe("apple").tree.clone();
        let key = |options: &procgena_tree::TreeOptions| {
            let key = options.cache_key();
            tree_key((key.pool, key.seed as u32), bake, 0, None, plain, &[])
        };

        // Two specimens of different Worlds and slots, each grown with its
        // seed, share a key exactly when their seeds agree.
        let seeded = |id: SpecimenId| {
            let mut options = apple.clone();
            options.default_seed = id.seed() as i32;
            options
        };
        let a = apple.specimen_id(1234, 5);
        let b = SpecimenId::new(99, apple.pool_id(), 0);
        let mut b_same = seeded(b);
        b_same.default_seed = seeded(a).default_seed;
        assert_eq!(key(&seeded(a)), key(&b_same));
        assert_ne!(key(&seeded(a)), key(&seeded(b)));

        let mut other_setting = seeded(a);
        other_setting.branch.levels += 1;
        assert_ne!(key(&seeded(a)), key(&other_setting));
    }
}
