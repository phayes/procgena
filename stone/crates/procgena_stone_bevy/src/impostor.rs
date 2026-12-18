//! Rock impostors: each generated rock is baked into an impostor (see
//! [`procgena_impostor_bevy`]) from its game-level mesh, and drawn as one quad
//! when it is small on screen, the last step of the shared drawing chain.

use std::sync::LazyLock;

use bevy::asset::UntypedAssetId;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use procgena_core::chain::{DistanceChain, Step};
use procgena_impostor_bevy::{
    BakePart, BakeSettings, Impostor, ImpostorKey, ImpostorMaterial, ImpostorQuad, ImpostorRequest,
    Impostors, ViewCoverage, frame_size_for, shader_fingerprint,
};

use crate::material::{StoneMaterial, bake_copy};
use crate::spawn::{
    Generated, SpawnSettings, StoneCache, StoneGenerating, StoneKey, StonePart, bevy_range,
};

/// How rocks' impostors are baked unless told otherwise: 8 × 8 views covering
/// viewers from straight above down to 45° below level, as for a boulder
/// seen up a hillside, each large enough for the biggest size on screen the
/// shared [`DistanceChain`] shows an impostor at (256 pixels with the
/// default chain), with a material texture so each rock is lit with its own
/// roughness, reflectance, metallic and occlusion. Set it on
/// [`StonePlugin::impostor`](crate::StonePlugin::impostor).
///
/// Each distinct rock is baked once, from its game-level mesh, in the
/// background the first time it is generated; until then its lower mesh is
/// drawn until the rock is culled. Impostors cast no shadows. To keep bakes
/// between runs, or ship them, add
/// [`ImpostorPlugin`](procgena_impostor_bevy::ImpostorPlugin) yourself with a
/// cache folder before [`StonePlugin`](crate::StonePlugin).
pub fn default_stone_impostor() -> BakeSettings {
    let frame = frame_size_for(DistanceChain::DEFAULT.largest_impostor_size());
    BakeSettings::new(8, frame)
        .with_coverage(ViewCoverage::from_lowest_elevation(-45.0))
        .with_material()
}

/// A rock's impostor, once baked, with the material that draws it.
#[derive(Clone, Debug)]
pub(crate) struct StoneImpostorAssets {
    pub(crate) impostor: Impostor,
    pub(crate) material: Handle<ImpostorMaterial>,
}

/// On a rock entity once its impostor part is spawned.
#[derive(Component, Debug, Default)]
pub(crate) struct StoneImpostorShown;

/// Asks the shared impostor cache for the impostor of every generated rock
/// that draws one, and keeps each one once it is baked.
pub(crate) fn request_impostors(
    mut commands: Commands,
    settings: Res<SpawnSettings>,
    mut impostors: ResMut<Impostors>,
    mut cache: ResMut<StoneCache>,
    mut materials: ResMut<Assets<StoneMaterial>>,
) {
    let Some(bake) = settings.impostor else {
        return;
    };
    for (key, generated) in cache.ready_without_impostor() {
        let impostor_key = stone_key(&key, bake, generated.textures);
        let ready = impostors
            .request(&mut commands, impostor_key, || {
                stone_request(impostor_key, &generated, &mut materials)
            })
            .cloned();
        let (Some(ready), Some(material)) = (ready, impostors.material(impostor_key)) else {
            continue;
        };
        let assets = StoneImpostorAssets {
            impostor: ready,
            material: material.clone(),
        };
        cache.impostor_ready(key, assets);
    }
}

/// The impostor key of the rock under `key`: its settings and seed, baked with
/// `bake`, its game level, the fingerprint of its painted textures
/// (`textures`, `None` when drawn without textures), the shaders that
/// make and draw it, and this crate's [`IMPOSTOR_REVISION`].
fn stone_key(key: &StoneKey, bake: BakeSettings, textures: Option<[u8; 8]>) -> ImpostorKey {
    let detail = key.detail().to_le_bytes();
    ImpostorKey::specimen(
        key.settings(),
        key.seed(),
        bake,
        &[
            &detail,
            &textures_part(textures),
            &procgena_texture_bevy::painter_fingerprint(),
            &*BAKE_SHADERS,
            &*GENERATOR_SHADERS,
            &IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// A rock's textures as an impostor key part: their fingerprint, or a
/// marker when it is drawn without textures.
pub(crate) fn textures_part(textures: Option<[u8; 8]>) -> [u8; 8] {
    textures.unwrap_or(procgena_texture_bevy::UNTEXTURED_KEY_PART)
}

/// The revision of this crate's CPU code that shapes rocks and their
/// impostors, in every rock's impostor key. Raise it whenever a change to
/// that code changes how a rock's impostor looks, so that impostors saved
/// before are baked again.
pub(crate) const IMPOSTOR_REVISION: u32 = 1;

/// The fingerprint of the shaders that grow and mesh rocks on the GPU, for
/// their impostor keys.
pub(crate) static GENERATOR_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    let sources: Vec<&str> = procgena_stone::shaders::COMPILED_WGSL
        .iter()
        .map(|(_, source)| *source)
        .collect();
    shader_fingerprint(&sources)
});

/// The fingerprint of the shaders rocks' bake copies draw with, for their
/// impostor keys.
pub(crate) static BAKE_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    shader_fingerprint(&[
        include_str!("shaders/stone.wesl"),
        include_str!("shaders/stone_material.wesl"),
        include_str!("shaders/stone_triplanar.wesl"),
    ])
});

/// The impostor request for the rock `generated` under impostor key `key`:
/// its game-level mesh with bake copies of its material, waiting for that
/// material's textures.
fn stone_request(
    key: ImpostorKey,
    generated: &Generated,
    materials: &mut Assets<StoneMaterial>,
) -> ImpostorRequest {
    let level = &generated.levels[Step::Game.index()];
    let mut parts = Vec::new();
    let mut wait_for: Vec<UntypedAssetId> = Vec::new();
    if let (Some(mesh), Some(source)) = (&level.mesh, materials.get(&level.material).cloned()) {
        let extension = &source.extension;
        wait_for.extend(
            [&extension.color, &extension.normal, &extension.orh]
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

/// Gives every finished rock whose impostor is ready an impostor part, and
/// ends its lower mesh where the impostor takes over.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn show_impostors(
    mut commands: Commands,
    cache: Res<StoneCache>,
    quad: Res<ImpostorQuad>,
    rocks: Query<
        (Entity, &StoneKey, Option<&Children>),
        (Without<StoneGenerating>, Without<StoneImpostorShown>),
    >,
    parts: Query<&StonePart>,
) {
    for (rock, key, children) in &rocks {
        let Some((generated, assets)) = cache.with_impostor(key) else {
            continue;
        };
        let Some(ranges) = &generated.impostor_ranges else {
            continue;
        };

        // Every step takes its bands with the impostor as the last step:
        // the lower mesh now fades out where the impostor fades in.
        for child in children.into_iter().flatten() {
            let Ok(part) = parts.get(*child) else {
                continue;
            };
            if let Some(range) = bevy_range(&ranges[part.step.index()]) {
                commands.entity(*child).insert(range);
            }
        }
        let mut impostor = commands.spawn((
            StonePart {
                step: Step::Impostor,
            },
            assets.impostor.bundle(&quad, assets.material.clone()),
            NotShadowCaster,
            ChildOf(rock),
        ));
        if let Some(range) = bevy_range(&ranges[Step::Impostor.index()]) {
            impostor.insert(range);
        }
        commands.entity(rock).insert(StoneImpostorShown);
    }
}

#[cfg(test)]
mod tests {
    use procgena_core::library::Library;

    use super::*;

    #[test]
    fn the_default_bake_fits_the_largest_impostor_on_screen() {
        let bake = default_stone_impostor();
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
        let options = procgena_stone::StoneOptions::default();
        let name = options.material.texture.clone();
        let [builtin, project, changed, renamed] = texture_libraries(&name, "renamed_copy");
        let bake = default_stone_impostor();
        let key = |library: &procgena_texture_bevy::AssetLibrary, texture: &str| {
            let mut used = options.clone();
            used.material.texture = texture.to_owned();
            let textures =
                procgena_texture_bevy::painted_fingerprint(Some(library), used.texture_names());
            // The rock's own id names its texture too, so the same id is
            // kept here to compare only what the textures add.
            stone_key(&StoneKey::of(&options), bake, Some(textures))
        };

        let base = key(&builtin, &name);
        assert_eq!(base, key(&project, &name), "built-in or project copy");
        assert_ne!(base, key(&changed, &name), "changed settings");
        assert_eq!(base, key(&renamed, "renamed_copy"), "renamed copy");
        assert_ne!(base, key(&builtin, "no_such_texture"), "missing texture");
        assert_ne!(
            base,
            stone_key(&StoneKey::of(&options), bake, None),
            "drawn without textures"
        );
    }

    #[test]
    fn a_rock_key_is_its_settings_and_seed() {
        let bake = default_stone_impostor();
        let key = |options: &procgena_stone::StoneOptions| {
            stone_key(&StoneKey::of(options), bake, None)
        };

        // A World's slot gives a rock its seed; built on its own with that
        // seed, the rock shares the slot's key, whichever World and slot it
        // came from.
        let base = procgena_stone::StoneOptions::default();
        let placed = base.variant(1234, 5, 0.0);
        let mut alone = base.clone();
        alone.default_seed = placed.default_seed;
        assert_eq!(key(&placed), key(&alone));

        // Another seed or another setting is another rock.
        assert_ne!(key(&placed), key(&base.variant(1234, 6, 0.0)));
        let mut larger = alone.clone();
        larger.scale *= 2.0;
        assert_ne!(key(&alone), key(&larger));
    }
}
