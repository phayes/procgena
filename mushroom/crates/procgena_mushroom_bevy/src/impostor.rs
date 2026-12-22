//! Mushroom impostors: each distinct mushroom, cluster or instanced body is
//! baked into an impostor (see [`procgena_impostor_bevy`]) from its game-level
//! mesh, and drawn as one quad when it is small on screen, the last step of
//! the shared drawing chain.

use std::sync::LazyLock;

use bevy::asset::UntypedAssetId;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use procgena_core::chain::{DistanceChain, Step};
use procgena_core::{LodRange, PoolId};
use procgena_core_bevy::instanced::{InstanceBatch, InstancedPart, InstancedSlot, PartMesh};
use procgena_impostor_bevy::{
    BakePart, BakeSettings, ImpostorKey, ImpostorQuad, ImpostorRequest, Impostors, ViewCoverage,
    frame_size_for, shader_fingerprint,
};
use procgena_mushroom::MushroomOptions;

use crate::material::{MushroomMaterial, bake_copy};
use crate::spawn::{MushroomPart, SpawnSettings, bevy_range};

/// How mushrooms' impostors are baked unless told otherwise: 8 × 8 views
/// covering viewers from straight above down to 45° below level, as for a
/// mushroom seen up a slope, each large enough for the biggest size on
/// screen the shared [`DistanceChain`] shows an impostor at (256 pixels with
/// the default chain), with a material texture so each is lit with its own
/// roughness, reflectance, metallic and occlusion. Set it on
/// [`MushroomPlugin::impostor`](crate::MushroomPlugin::impostor).
///
/// Each distinct mushroom or cluster, and each distinct body in an attachment,
/// is baked once, from its game-level mesh, in the background the first time
/// it is built; until then its lower mesh is drawn until it is culled.
/// Impostors cast no shadows. To keep bakes between runs, or ship them, add
/// [`ImpostorPlugin`](procgena_impostor_bevy::ImpostorPlugin) yourself with a
/// cache folder before [`MushroomPlugin`](crate::MushroomPlugin).
pub fn default_mushroom_impostor() -> BakeSettings {
    let frame = frame_size_for(DistanceChain::DEFAULT.largest_impostor_size());
    BakeSettings::new(8, frame)
        .with_coverage(ViewCoverage::from_lowest_elevation(-45.0))
        .with_material()
}

/// What a mushroom or attachment is baked as, which keeps the impostors of a
/// whole cluster and of one instanced body apart.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BakedAs {
    /// A single mushroom or cluster, every member included.
    Single,
    /// Piece `piece` of a instanced specimen: one body.
    Piece(u32),
}

/// The impostor key of a mushroom or cluster built from settings
/// `specimen` (their kind and content hash, as `MushroomOptions::pool`
/// gives them) with seed `seed`, baked as `baked_as` with `bake`, from a
/// game level whose content hash is `game_level`, with the texture size in
/// `settings`, the fingerprint of the textures painted on it (`painted`,
/// see [`painted_fingerprint`]), the shaders that grow and draw it, and
/// [`IMPOSTOR_REVISION`].
pub(crate) fn impostor_key(
    specimen: PoolId,
    seed: u32,
    baked_as: BakedAs,
    game_level: u64,
    bake: BakeSettings,
    settings: &SpawnSettings,
    painted: [u8; 8],
) -> ImpostorKey {
    let baked_as = match baked_as {
        BakedAs::Single => "single".to_owned(),
        BakedAs::Piece(piece) => format!("piece {piece}"),
    };
    // The size picks the painted images' resolution, or `None` that there
    // are none.
    let textures = format!("{:?}", settings.textures);
    ImpostorKey::specimen(
        specimen,
        seed,
        bake,
        &[
            baked_as.as_bytes(),
            &game_level.to_le_bytes(),
            textures.as_bytes(),
            &painted,
            &procgena_texture_bevy::painter_fingerprint(),
            &*BAKE_SHADERS,
            &*GENERATOR_SHADERS,
            &IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// The fingerprint of the textures painted on bodies built from `options`,
/// as `library` resolves them, for [`impostor_key`]; a fixed marker when
/// they are drawn without textures (`textured` is false). With no library,
/// every texture counts as missing, as it does when painting.
pub(crate) fn painted_fingerprint<'a>(
    options: impl IntoIterator<Item = &'a MushroomOptions>,
    library: Option<&procgena_texture_bevy::AssetLibrary>,
    textured: bool,
) -> [u8; 8] {
    if !textured {
        return procgena_texture_bevy::UNTEXTURED_KEY_PART;
    }
    let names = options.into_iter().flat_map(MushroomOptions::texture_names);
    procgena_texture_bevy::painted_fingerprint(library, names)
}

/// The revision of this crate's CPU code that shapes mushrooms and their
/// impostors, in every mushroom's impostor key. Raise it whenever a change
/// to that code changes how a mushroom's impostor looks, so that impostors
/// saved before are baked again.
const IMPOSTOR_REVISION: u32 = 1;

/// The fingerprint of the shaders that grow and mesh mushrooms on the GPU,
/// for their impostor keys.
static GENERATOR_SHADERS: LazyLock<[u8; 8]> =
    LazyLock::new(|| shader_fingerprint(&procgena_mushroom::gpu::SHADERS));

/// The fingerprint of the shaders mushrooms' bake copies draw with, for
/// their impostor keys.
static BAKE_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    shader_fingerprint(&[
        include_str!("shaders/mushroom_vertex.wesl"),
        include_str!("shaders/mushroom_fragment.wesl"),
        include_str!("shaders/mushroom_triplanar.wesl"),
    ])
});

/// On a single mushroom or cluster until its impostor is drawn: what to
/// bake it from, and where each step is drawn once the impostor is there.
#[derive(Component)]
pub(crate) struct SingleImpostor {
    /// The impostor to ask the shared cache for.
    pub(crate) key: ImpostorKey,
    /// For each variant, the game-level meshes of the members drawn with it,
    /// placed as in the cluster, with the material that draws them.
    pub(crate) parts: Vec<(Mesh, Handle<MushroomMaterial>)>,
    /// Each step's fade band by [`Step::index`], the impostor included.
    pub(crate) ranges: [LodRange; 3],
}

/// On an attachment until every body's impostor is drawn: each slot's impostor
/// key, by slot, or `None` once that slot draws its impostor or has nothing
/// to bake.
#[derive(Component)]
pub(crate) struct BatchImpostors {
    waiting: Vec<Option<ImpostorKey>>,
}

impl BatchImpostors {
    /// Waits for the impostor of every slot in `slots`, where slot `i` was
    /// built from a game level with content hash `game_levels[i]` and
    /// painted with textures whose fingerprint is `painted[i]` (see
    /// [`painted_fingerprint`]).
    pub(crate) fn new(
        slots: &[InstancedSlot],
        game_levels: &[u64],
        painted: &[[u8; 8]],
        bake: BakeSettings,
        settings: &SpawnSettings,
    ) -> Self {
        let waiting = slots
            .iter()
            .zip(game_levels)
            .zip(painted)
            .map(|((slot, &game_level), &painted)| {
                let baked_as = BakedAs::Piece(slot.piece);
                // A placed body is grown from its specimen's seed.
                Some(impostor_key(
                    slot.specimen.pool,
                    slot.specimen.seed(),
                    baked_as,
                    game_level,
                    bake,
                    settings,
                    painted,
                ))
            })
            .collect();
        Self { waiting }
    }
}

/// Asks the shared impostor cache for the impostor of every single mushroom
/// or cluster waiting for one, and once it is baked, draws it after the
/// lower mesh. Does nothing until the impostor plugin's resources exist.
pub(crate) fn show_single_impostors(
    mut commands: Commands,
    impostors: Option<ResMut<Impostors>>,
    quad: Option<Res<ImpostorQuad>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MushroomMaterial>>,
    singles: Query<(Entity, &SingleImpostor, Option<&Children>)>,
    parts: Query<&MushroomPart>,
) {
    let (Some(mut impostors), Some(quad)) = (impostors, quad) else {
        return;
    };
    for (entity, waiting, children) in &singles {
        let key = waiting.key;
        let ready = impostors
            .request(&mut commands, key, || {
                let parts = waiting
                    .parts
                    .iter()
                    .map(|(mesh, material)| (meshes.add(mesh.clone()), material.clone()))
                    .collect();
                bake_request(key, parts, &mut materials)
            })
            .cloned();
        let (Some(ready), Some(material)) = (ready, impostors.material(key).cloned()) else {
            continue;
        };

        // Every step takes its band with the impostor as the last step: the
        // lower mesh now fades out where the impostor fades in.
        for child in children.into_iter().flatten() {
            let Ok(part) = parts.get(*child) else {
                continue;
            };
            if let Some(range) = bevy_range(&waiting.ranges[part.step.index()]) {
                commands.entity(*child).insert(range);
            }
        }
        let mut impostor = commands.spawn((
            MushroomPart {
                instance: 0,
                step: Step::Impostor,
            },
            ready.bundle(&quad, material),
            NotShadowCaster,
            ChildOf(entity),
        ));
        if let Some(range) = bevy_range(&waiting.ranges[Step::Impostor.index()]) {
            impostor.insert(range);
        }
        commands.entity(entity).remove::<SingleImpostor>();
    }
}

/// Asks the shared impostor cache for the impostor of every instanced body
/// waiting for one, and once it is baked, adds it to the body's slot as its
/// last level. Does nothing until the impostor plugin's resources exist.
pub(crate) fn show_attachment_impostors(
    mut commands: Commands,
    impostors: Option<ResMut<Impostors>>,
    quad: Option<Res<ImpostorQuad>>,
    mut materials: ResMut<Assets<MushroomMaterial>>,
    mut attachments: Query<(Entity, &mut InstanceBatch, &mut BatchImpostors)>,
) {
    let (Some(mut impostors), Some(quad)) = (impostors, quad) else {
        return;
    };
    for (entity, mut attachment, mut pending) in &mut attachments {
        let mut changed: Option<Vec<InstancedSlot>> = None;
        for (index, waiting) in pending.waiting.iter_mut().enumerate() {
            let Some(key) = *waiting else {
                continue;
            };
            let game = attachment.slots[index]
                .parts
                .iter()
                .find(|part| part.step == Step::Game);
            let Some(InstancedPart {
                mesh: PartMesh::Mesh(mesh),
                material,
                ..
            }) = game
            else {
                // Nothing to bake.
                *waiting = None;
                continue;
            };
            let source = (mesh.clone(), material.clone().typed::<MushroomMaterial>());
            let ready = impostors
                .request(&mut commands, key, || {
                    bake_request(key, vec![source], &mut materials)
                })
                .is_some();
            let Some(material) = impostors.material(key).filter(|_| ready).cloned() else {
                continue;
            };

            // The impostor becomes the slot's last step, and the lower mesh
            // now ends where it takes over.
            let slots = changed.get_or_insert_with(|| attachment.slots.to_vec());
            slots[index].parts.push(InstancedPart {
                step: Step::Impostor,
                mesh: PartMesh::Mesh(quad.0.clone()),
                material: material.untyped(),
            });
            slots[index].impostor = true;
            *waiting = None;
        }
        if let Some(slots) = changed {
            attachment.slots = slots.into();
        }
        if pending.waiting.iter().all(Option::is_none) {
            commands.entity(entity).remove::<BatchImpostors>();
        }
    }
}

/// The bake request under `key` for `parts`, each a mesh in the object's own
/// coordinates with the material that draws it: bake copies of each
/// material, waiting for its textures.
fn bake_request(
    key: ImpostorKey,
    parts: Vec<(Handle<Mesh>, Handle<MushroomMaterial>)>,
    materials: &mut Assets<MushroomMaterial>,
) -> ImpostorRequest {
    let mut bake_parts = Vec::new();
    let mut wait_for: Vec<UntypedAssetId> = Vec::new();
    for (mesh, source) in parts {
        let Some(source) = materials.get(&source).cloned() else {
            continue;
        };
        let extension = &source.extension;
        wait_for.extend(
            [
                &extension.cap_color,
                &extension.cap_normal,
                &extension.cap_orh,
                &extension.stem_color,
                &extension.stem_normal,
                &extension.stem_orh,
            ]
            .into_iter()
            .flatten()
            .map(|texture| texture.id().untyped()),
        );
        bake_parts.push(BakePart::new(mesh, |output| {
            materials.add(bake_copy(&source, output))
        }));
    }
    ImpostorRequest {
        key,
        parts: bake_parts,
        wait_for,
    }
}

#[cfg(test)]
mod tests {
    use procgena_core::library::Library;

    use super::*;

    #[test]
    fn the_default_bake_fits_the_largest_impostor_on_screen() {
        let bake = default_mushroom_impostor();
        assert_eq!(bake.frame_size, 256);
        let largest = DistanceChain::DEFAULT.largest_impostor_size();
        assert!(
            bake.frame_size as f32
                >= largest * procgena_impostor_bevy::REFERENCE_SCREEN_HEIGHT as f32
        );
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
        const NAME: &str = "striated_grey_granite";
        let [builtin, project, changed, renamed] = texture_libraries(NAME, "renamed_copy");
        let settings = SpawnSettings {
            impostor: Some(default_mushroom_impostor()),
            textures: Some(procgena_mushroom::TextureSize::Size1k),
        };
        // One settings hash and seed are kept here, to compare only what
        // the textures add.
        let pool = procgena_core::PoolId::new(
            procgena_core::GeneratorKind::from_key("mushroom.test.kind"),
            procgena_core::OptionsHash(1),
        );
        let key_with =
            |settings: &SpawnSettings, library: &procgena_texture_bevy::AssetLibrary, cap: &str| {
                let mut options = MushroomOptions::default();
                options.material.cap_texture = Some(cap.to_owned());
                let textured = settings.textures.is_some();
                let painted = painted_fingerprint([&options], Some(library), textured);
                impostor_key(
                    pool,
                    3,
                    BakedAs::Single,
                    7,
                    default_mushroom_impostor(),
                    settings,
                    painted,
                )
            };
        let key = |library, cap| key_with(&settings, library, cap);

        let base = key(&builtin, NAME);
        assert_eq!(base, key(&project, NAME), "built-in or project copy");
        assert_ne!(base, key(&changed, NAME), "changed settings");
        assert_eq!(base, key(&renamed, "renamed_copy"), "renamed copy");
        assert_ne!(base, key(&builtin, "no_such_texture"), "missing texture");

        // The texture size picks the painted images' resolution, and
        // without textures nothing is painted, whatever the library holds.
        let small = SpawnSettings {
            textures: Some(procgena_mushroom::TextureSize::Size512),
            ..settings.clone()
        };
        assert_ne!(base, key_with(&small, &builtin, NAME), "texture size");
        let plain = SpawnSettings {
            textures: None,
            ..settings.clone()
        };
        assert_eq!(
            key_with(&plain, &builtin, NAME),
            key_with(&plain, &changed, NAME),
            "drawn without textures"
        );
    }

    #[test]
    fn a_mushroom_key_is_its_settings_and_seed() {
        let settings = SpawnSettings {
            impostor: Some(default_mushroom_impostor()),
            textures: None,
        };
        let key = |pool, seed, baked_as| {
            impostor_key(
                pool,
                seed,
                baked_as,
                7,
                default_mushroom_impostor(),
                &settings,
                *b"painted ",
            )
        };

        // A placed body is keyed by its specimen's settings and seed; one
        // built on its own from those settings with that seed shares the
        // key, whichever World and slot the seed came from.
        let base = MushroomOptions::default();
        let placed = procgena_core::SpecimenId::new(1234, base.pool(), 5);
        let mut alone = base.clone();
        alone.default_seed = placed.seed();
        let piece = BakedAs::Piece(0);
        assert_eq!(
            key(placed.pool, placed.seed(), piece),
            key(alone.pool(), alone.default_seed, piece)
        );

        // Another seed, setting or way of baking is another impostor.
        let base_key = key(alone.pool(), alone.default_seed, piece);
        assert_ne!(base_key, key(alone.pool(), alone.default_seed + 1, piece));
        let mut more = alone.clone();
        more.cluster.stems += 1;
        assert_ne!(base_key, key(more.pool(), more.default_seed, piece));
        assert_ne!(
            base_key,
            key(alone.pool(), alone.default_seed, BakedAs::Single)
        );
    }
}
