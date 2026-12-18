//! Dead wood impostors: each built piece is baked into an impostor (see
//! [`procgena_impostor_bevy`]) from its game-level mesh, and drawn as one quad
//! when it is small on screen, the last step of the shared drawing chain.

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::asset::{AssetPath, UntypedAssetId};
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use procgena_core::ContentHasher;
use procgena_core::chain::{DistanceChain, Step};
use procgena_core_bevy::instanced::{InstanceBatch, InstancedStandardMaterial};
use procgena_core_bevy::{LodQuality, visibility_range};
use procgena_deadwood::{DeadwoodOptions, LeafMap, TextureCompression, leaf_texture_path};
use procgena_impostor_bevy::{
    BakePart, BakeSettings, BakeStandardMaterial, Impostor, ImpostorKey, ImpostorMaterial,
    ImpostorQuad, ImpostorRequest, Impostors, ViewCoverage, bake_standard, frame_size_for,
    shader_fingerprint,
};

use crate::material::{DeadwoodMaterial, bake_copy};
use crate::spawn::{
    Building, DeadwoodCache, DeadwoodGenerating, DeadwoodImpostorShown, DeadwoodParams,
    DeadwoodPart, DeadwoodPartKind, DrawnVariants, SpawnSettings, VariantAssets, VariantKey,
    chain_ranges, with_impostor,
};

/// How dead wood impostors are baked unless told otherwise: 8 × 8 views
/// covering viewers from straight above down to 45° below level, as for a
/// log seen up a hillside, each large enough for the biggest size on screen
/// the shared [`DistanceChain`] shows an impostor at (256 pixels with the
/// default chain), with a material texture so each piece is lit with its
/// own roughness, reflectance, metallic and occlusion. Set it on
/// [`DeadwoodPlugin::impostor`](crate::DeadwoodPlugin::impostor).
///
/// Each distinct piece is baked once, from its game-level mesh, in the
/// background the first time it is built; until then its lower mesh is
/// drawn until the piece is culled. Impostors cast no shadows. To keep
/// bakes between runs, or ship them, add
/// [`ImpostorPlugin`](procgena_impostor_bevy::ImpostorPlugin) yourself with a
/// cache folder before [`DeadwoodPlugin`](crate::DeadwoodPlugin).
pub fn default_deadwood_impostor() -> BakeSettings {
    let frame = frame_size_for(DistanceChain::DEFAULT.largest_impostor_size());
    BakeSettings::new(8, frame)
        .with_coverage(ViewCoverage::from_lowest_elevation(-45.0))
        .with_material()
}

/// A piece's impostor, once baked, with the quad and material that draw
/// it.
#[derive(Clone, Debug)]
pub(crate) struct DeadwoodImpostorAssets {
    pub(crate) impostor: Impostor,
    pub(crate) quad: Handle<Mesh>,
    pub(crate) material: Handle<ImpostorMaterial>,
}

/// Asks the shared impostor cache for the impostor of every uploaded
/// variant that has none yet, and keeps each one once it is baked.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(crate) fn request_impostors(
    mut commands: Commands,
    settings: Res<SpawnSettings>,
    quad: Res<ImpostorQuad>,
    mut impostors: ResMut<Impostors>,
    mut cache: ResMut<DeadwoodCache>,
    mut materials: ResMut<Assets<DeadwoodMaterial>>,
    standard: Res<Assets<InstancedStandardMaterial>>,
    mut bake_materials: ResMut<Assets<BakeStandardMaterial>>,
    mut cards: ResMut<CardFingerprints>,
    asset_server: Res<AssetServer>,
) {
    let Some(bake) = settings.impostor else {
        return;
    };
    cards.poll();
    let waiting: Vec<(VariantKey, std::sync::Arc<VariantAssets>)> = cache
        .variants
        .iter()
        .filter(|(key, _)| !cache.impostors.contains_key(key))
        .map(|(key, variant)| (*key, variant.clone()))
        .collect();
    for (key, variant) in waiting {
        // Variants with textured leaves wait for their card files to be
        // read.
        let fingerprint = match &variant.cards {
            Some(files) => match cards.get(files, &asset_server) {
                Some(fingerprint) => Some(fingerprint),
                None => continue,
            },
            None => None,
        };
        let impostor_key = variant_key(key, bake, &settings, variant.textures, fingerprint);
        let ready = impostors
            .request(&mut commands, impostor_key, || {
                bake_request(
                    impostor_key,
                    &variant,
                    &mut materials,
                    &standard,
                    &mut bake_materials,
                )
            })
            .cloned();
        let (Some(ready), Some(material)) = (ready, impostors.material(impostor_key)) else {
            continue;
        };
        let assets = DeadwoodImpostorAssets {
            impostor: ready,
            quad: quad.0.clone(),
            material: material.clone(),
        };
        cache.impostors.insert(key, assets);
    }
}

/// The impostor key of the variant under `key`: its pool, seed and game
/// level, baked with `bake`, with the texture size in use, the fingerprint
/// of its painted textures (`painted`, `None` without textures), what its
/// leaf card files hold (`cards`, `None` without textured leaves), the
/// shaders that grow and draw it, and [`IMPOSTOR_REVISION`].
fn variant_key(
    key: VariantKey,
    bake: BakeSettings,
    settings: &SpawnSettings,
    painted: Option<[u8; 8]>,
    cards: Option<CardFingerprint>,
) -> ImpostorKey {
    // The size picks the painted bark and end-grain images' resolution,
    // and `painted` what they are painted from; the cards are named by
    // what their files hold, wherever they are found.
    let textures = match &settings.textures {
        Some(t) => format!("recipe-bark-{}", t.size.as_str()),
        None => "plain".to_owned(),
    };
    let painted = painted.unwrap_or(procgena_texture_bevy::UNTEXTURED_KEY_PART);
    let cards = match cards {
        None => *b"no cards",
        Some(CardFingerprint::Read(bytes)) => bytes,
        Some(CardFingerprint::Unreadable) => *b"unread  ",
    };
    ImpostorKey::pool_part(
        key.pool,
        "deadwood",
        bake,
        &[
            &key.seed.to_le_bytes(),
            &key.game_level.to_le_bytes(),
            textures.as_bytes(),
            &painted,
            &cards,
            &procgena_texture_bevy::painter_fingerprint(),
            &*BAKE_SHADERS,
            &*GENERATOR_SHADERS,
            &IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// The fingerprint of the bark and end-grain textures painted on a piece
/// built from `options`, as `library` resolves them, for its impostor key.
/// With no library, every texture counts as missing, as it does when
/// painting.
pub(crate) fn painted_fingerprint(
    options: &DeadwoodOptions,
    library: Option<&procgena_texture_bevy::AssetLibrary>,
) -> [u8; 8] {
    procgena_texture_bevy::painted_fingerprint(library, options.texture_names())
}

/// The leaf card files a variant's leaves are drawn with: texture set
/// `set` in the `compression` edition, under the asset folder `root`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CardFiles {
    pub(crate) root: String,
    pub(crate) set: String,
    pub(crate) compression: TextureCompression,
}

impl CardFiles {
    /// The asset paths of the colour and normal files.
    fn paths(&self) -> [String; 2] {
        LeafMap::ALL.map(|map| {
            format!(
                "{}/{}",
                self.root,
                leaf_texture_path(&self.set, map, self.compression)
            )
        })
    }
}

/// What a variant's leaf card files hold, for its impostor key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardFingerprint {
    /// A hash of the bytes of the colour file, then the normal file.
    Read([u8; 8]),
    /// One of the files could not be read; the error was logged.
    Unreadable,
}

/// The fingerprints of the leaf card files in use, read once each in the
/// background.
#[derive(Resource, Default)]
pub(crate) struct CardFingerprints {
    known: HashMap<CardFiles, CardFingerprint>,
    reading: HashMap<CardFiles, Task<CardFingerprint>>,
}

impl CardFingerprints {
    /// The fingerprint of `files`, or `None` while they are read. Starts
    /// reading them through `asset_server` the first time it is asked.
    fn get(&mut self, files: &CardFiles, asset_server: &AssetServer) -> Option<CardFingerprint> {
        if let Some(known) = self.known.get(files) {
            return Some(*known);
        }
        if !self.reading.contains_key(files) {
            let task = IoTaskPool::get().spawn(read_cards(asset_server.clone(), files.clone()));
            self.reading.insert(files.clone(), task);
        }
        None
    }

    /// Keeps the fingerprints whose files have been read.
    fn poll(&mut self) {
        let finished: Vec<(CardFiles, CardFingerprint)> = self
            .reading
            .iter_mut()
            .filter_map(|(files, task)| {
                block_on(poll_once(task)).map(|fingerprint| (files.clone(), fingerprint))
            })
            .collect();
        for (files, fingerprint) in finished {
            self.reading.remove(&files);
            self.known.insert(files, fingerprint);
        }
    }
}

/// Reads `files` through `asset_server`'s asset sources, as they are
/// stored, and hashes their bytes. Logs an error and returns
/// [`CardFingerprint::Unreadable`] if one can't be read.
async fn read_cards(asset_server: AssetServer, files: CardFiles) -> CardFingerprint {
    let mut hasher = ContentHasher::new();
    for path in files.paths() {
        let asset_path = AssetPath::parse(&path);
        let read = async {
            let source = asset_server
                .get_source(asset_path.source())
                .map_err(|e| e.to_string())?;
            let mut reader = source
                .reader()
                .read(asset_path.path())
                .await
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            reader
                .read_to_end(&mut bytes)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(bytes)
        };
        match read.await {
            Ok(bytes) => hasher.write_bytes(&bytes),
            Err(error) => {
                error!(
                    "procgena_deadwood_bevy: cannot read leaf card file {path} for impostor \
                     keys: {error}"
                );
                return CardFingerprint::Unreadable;
            }
        }
    }
    CardFingerprint::Read(hasher.finish().to_le_bytes())
}

/// The revision of this crate's CPU code that shapes dead wood and its
/// impostors, in every dead wood impostor key. Raise it whenever a change
/// to that code changes how an impostor looks, so that impostors saved
/// before are baked again.
const IMPOSTOR_REVISION: u32 = 1;

/// The fingerprint of the shaders that grow and mesh dead wood on the GPU,
/// for its impostor keys.
static GENERATOR_SHADERS: LazyLock<[u8; 8]> =
    LazyLock::new(|| shader_fingerprint(&procgena_deadwood::gpu::SHADERS));

/// The fingerprint of the shaders dead wood's bake copies draw with, for
/// its impostor keys. Leaf cards' copies draw with the impostor crate's
/// own bake shader, which every key covers.
static BAKE_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    shader_fingerprint(&[
        include_str!("shaders/deadwood_vertex.wesl"),
        include_str!("shaders/deadwood_fragment.wesl"),
        include_str!("shaders/deadwood_billboard.wesl"),
    ])
});

/// The bake request for `variant` under impostor key `key`: its game-level
/// round stems, strips and leaf cards with bake copies of their materials,
/// waiting for those materials' textures.
fn bake_request(
    key: ImpostorKey,
    variant: &VariantAssets,
    materials: &mut Assets<DeadwoodMaterial>,
    standard: &Assets<InstancedStandardMaterial>,
    bake_materials: &mut Assets<BakeStandardMaterial>,
) -> ImpostorRequest {
    let level = &variant.levels[Step::Game.index()];
    let mut parts = Vec::new();
    let mut wait_for: Vec<UntypedAssetId> = Vec::new();
    let wood = level
        .surfaces
        .iter()
        .map(|(mesh, material)| (mesh, material))
        .chain(
            level
                .ribbon
                .iter()
                .map(|(mesh, material, _)| (mesh, material)),
        );
    for (mesh, material) in wood {
        let Some(source) = materials.get(material).cloned() else {
            continue;
        };
        let extension = &source.extension;
        wait_for.extend(
            [
                &extension.bark_color,
                &extension.bark_normal,
                &extension.bark_roughness,
                &extension.end_color,
                &extension.end_normal,
            ]
            .into_iter()
            .flatten()
            .map(|t| t.id().untyped()),
        );
        parts.push(BakePart::new(mesh.clone(), |output| {
            materials.add(bake_copy(&source, output))
        }));
    }
    if let Some((mesh, material)) = &level.leaves
        && let Some(source) = standard.get(material)
    {
        let base = &source.base;
        wait_for.extend(
            [&base.base_color_texture, &base.normal_map_texture]
                .into_iter()
                .flatten()
                .map(|t| t.id().untyped()),
        );
        parts.push(BakePart::new(mesh.clone(), |output| {
            bake_materials.add(bake_standard(base, output))
        }));
    }
    ImpostorRequest {
        key,
        parts,
        wait_for,
    }
}

/// Gives every built single piece whose impostor is ready an impostor part,
/// and ends its lower mesh where the impostor takes over.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn show_impostors(
    mut commands: Commands,
    cache: Res<DeadwoodCache>,
    quad: Res<ImpostorQuad>,
    quality: Res<LodQuality>,
    pieces: Query<
        (Entity, &DrawnVariants, Option<&Children>),
        (
            With<DeadwoodParams>,
            Without<DeadwoodGenerating>,
            Without<Building>,
            Without<DeadwoodImpostorShown>,
        ),
    >,
    parts: Query<&DeadwoodPart>,
) {
    for (piece, drawn, children) in &pieces {
        let Some(key) = drawn.0.first() else {
            continue;
        };
        let (Some(variant), Some(assets)) = (cache.variants.get(key), cache.impostors.get(key))
        else {
            continue;
        };
        let ranges = chain_ranges(variant.size, quality.0).map(|r| visibility_range(&r));

        // Every step takes its bands with the impostor as the last step:
        // the lower mesh now fades out where the impostor fades in.
        for child in children.into_iter().flatten() {
            if let Ok(part) = parts.get(*child) {
                let range: VisibilityRange = ranges[part.step.index()].clone();
                commands.entity(*child).insert(range);
            }
        }
        commands.spawn((
            DeadwoodPart {
                instance: 0,
                step: Step::Impostor,
                kind: DeadwoodPartKind::Impostor,
            },
            assets.impostor.bundle(&quad, assets.material.clone()),
            NotShadowCaster,
            ranges[Step::Impostor.index()].clone(),
            ChildOf(piece),
        ));
        commands.entity(piece).insert(DeadwoodImpostorShown);
    }
}

/// Gives each ecotope's slots the impostors of their variants as they are
/// baked.
pub(crate) fn show_ecotope_impostors(
    cache: Res<DeadwoodCache>,
    mut ecotopes: Query<(&DrawnVariants, &mut InstanceBatch)>,
) {
    if cache.impostors.is_empty() {
        return;
    }
    for (drawn, mut ecotope) in &mut ecotopes {
        let missing =
            |(slot, key): (&procgena_core_bevy::instanced::InstancedSlot, &VariantKey)| {
                !slot.impostor && cache.impostors.contains_key(key)
            };
        if !ecotope.slots.iter().zip(&drawn.0).any(missing) {
            continue;
        }
        let slots: Vec<_> = ecotope
            .slots
            .iter()
            .zip(&drawn.0)
            .map(|(slot, key)| match cache.impostors.get(key) {
                Some(impostor) => with_impostor(slot.clone(), impostor),
                None => slot.clone(),
            })
            .collect();
        ecotope.slots = slots.into();
    }
}

#[cfg(test)]
mod tests {
    use procgena_core::library::Library;

    use super::*;

    #[test]
    fn the_default_bake_fits_the_largest_impostor_on_screen() {
        let bake = default_deadwood_impostor();
        let largest = DistanceChain::DEFAULT.largest_impostor_size();
        assert!(
            bake.frame_size as f32
                >= largest * procgena_impostor_bevy::REFERENCE_SCREEN_HEIGHT as f32
        );
    }

    #[test]
    fn keys_name_what_the_card_files_hold_not_where_they_are() {
        // An asset folder with the same cards under two roots, and other
        // bytes under a third.
        let assets =
            std::env::temp_dir().join(format!("procgena_deadwood_cards_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&assets);
        let files = |root: &str| CardFiles {
            root: root.to_owned(),
            set: "test_leaves".to_owned(),
            compression: TextureCompression::Bc7,
        };
        for (root, bytes) in [("a", b"cards"), ("b", b"cards"), ("c", b"other")] {
            for path in files(root).paths() {
                let path = assets.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            }
        }
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: assets.to_string_lossy().into_owned(),
                ..default()
            },
        ));
        let server = app.world().resource::<AssetServer>().clone();
        let read = |root: &str| block_on(read_cards(server.clone(), files(root)));

        // Keys for one variant with each root's cards.
        let variant = VariantKey {
            pool: procgena_core::PoolId::new(
                procgena_deadwood::DEADWOOD_KIND,
                procgena_core::OptionsHash(1),
            ),
            seed: 2,
            game_level: 3,
        };
        let settings = SpawnSettings {
            textures: Some(crate::spawn::TextureSettings {
                root: "unused".to_owned(),
                size: procgena_deadwood::TextureSize::Size1k,
                compression: TextureCompression::Bc7,
            }),
            impostor: Some(default_deadwood_impostor()),
        };
        let key = |cards| {
            variant_key(
                variant,
                default_deadwood_impostor(),
                &settings,
                Some(*b"painted "),
                cards,
            )
        };
        let [a, b, c, missing] = ["a", "b", "c", "missing"].map(read);
        assert!(matches!(a, CardFingerprint::Read(_)));
        assert_eq!(missing, CardFingerprint::Unreadable);

        // The same bytes under another root give the same key; other
        // bytes, unreadable files or no cards give other keys.
        assert_eq!(key(Some(a)), key(Some(b)));
        assert_ne!(key(Some(a)), key(Some(c)));
        assert_ne!(key(Some(a)), key(Some(missing)));
        assert_ne!(key(Some(a)), key(None));
        assert_ne!(key(Some(missing)), key(None));
        let _ = std::fs::remove_dir_all(&assets);
    }

    /// Libraries for key tests: the built-in textures alone; with a project
    /// texture named `name` holding the built-in texture's settings; with
    /// one holding other settings; and with a copy of it named `renamed`.
    fn texture_libraries(name: &str, renamed: &str) -> [procgena_texture_bevy::AssetLibrary; 4] {
        let mut app = App::new();
        procgena_texture_bevy::install(&mut app);
        let builtin: Library = (**app
            .world()
            .resource::<procgena_texture_bevy::AssetLibrary>())
        .clone();
        let settings = builtin.settings("texture", name).unwrap();
        assert!(settings["roughness"].is_number(), "{settings}");
        let mut changed = settings.clone();
        changed["roughness"] = 0.05.into();
        let with = |key: &str, settings: String| {
            let mut library = builtin.clone();
            let text = format!("texture: {settings}\n");
            library.add("texture", key, &text, None).unwrap();
            procgena_texture_bevy::AssetLibrary::new(library)
        };
        [
            procgena_texture_bevy::AssetLibrary::new(builtin.clone()),
            with(name, settings.to_string()),
            with(name, changed.to_string()),
            with(renamed, settings.to_string()),
        ]
    }

    #[test]
    fn keys_follow_the_texture_settings_not_where_or_under_which_name() {
        let options = DeadwoodOptions::default();
        let name = options.material.bark_texture.clone().unwrap();
        let [builtin, project, changed, renamed] = texture_libraries(&name, "renamed_copy");
        let settings = SpawnSettings {
            textures: Some(crate::spawn::TextureSettings {
                root: "unused".to_owned(),
                size: procgena_deadwood::TextureSize::Size1k,
                compression: TextureCompression::Bc7,
            }),
            impostor: Some(default_deadwood_impostor()),
        };
        // The piece's pool names its textures too, so one variant key is
        // kept here to compare only what the textures add.
        let variant = VariantKey::of(&options);
        let key = |library: &procgena_texture_bevy::AssetLibrary, bark: &str| {
            let mut used = options.clone();
            used.material.bark_texture = Some(bark.to_owned());
            let painted = painted_fingerprint(&used, Some(library));
            variant_key(
                variant,
                default_deadwood_impostor(),
                &settings,
                Some(painted),
                None,
            )
        };

        let base = key(&builtin, &name);
        assert_eq!(base, key(&project, &name), "built-in or project copy");
        assert_ne!(base, key(&changed, &name), "changed settings");
        assert_eq!(base, key(&renamed, "renamed_copy"), "renamed copy");
        assert_ne!(base, key(&builtin, "no_such_texture"), "missing texture");

        // The texture size picks the painted images' resolution.
        let mut small = settings.clone();
        small.textures.as_mut().unwrap().size = procgena_deadwood::TextureSize::Size512;
        let painted = painted_fingerprint(&options, Some(&builtin));
        let sized = variant_key(
            variant,
            default_deadwood_impostor(),
            &small,
            Some(painted),
            None,
        );
        assert_ne!(base, sized, "texture size");
    }
}
