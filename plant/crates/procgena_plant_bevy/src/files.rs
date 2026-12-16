//! Load plant and Ecotope files as assets, so a game can change the grass's
//! look without rebuilding.
//!
//! `.plant.yml` and `.ecotope.yml` files load as [`PlantRecipeAsset`]
//! and [`CoverAsset`] assets. Bevy's `file_watcher` feature
//! reloads them when files change; copy the updated settings to the
//! `PlantCover` component to show the changes. `procgena_biome` reads
//! the Ecotope and `procgena_plant` reads individual plant specimens.

use std::path::{Path, PathBuf};

use bevy::app::{App, Plugin};
use bevy::asset::io::Reader;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::{Asset, AssetApp, AssetLoader, LoadContext};
use bevy::reflect::{Reflect, TypePath};

use crate::{CompiledCover, PlantFileError, PlantRecipe};

/// A [`PlantRecipe`] loaded from a `.plant.yml` file.
#[derive(Asset, Debug, Clone, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub struct PlantRecipeAsset(pub PlantRecipe);

/// A [`CompiledCover`] loaded from a `.ecotope.yml` file.
#[derive(Asset, Debug, Clone, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub struct CoverAsset(pub CompiledCover);

/// The key of a loaded file: its name without the `.plant.yml` or
/// `.ecotope.yml` extension.
fn file_key(load_context: &LoadContext<'_>, extension: &str) -> String {
    let name = load_context
        .path()
        .path()
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.strip_suffix(extension).unwrap_or(&name).to_owned()
}

/// Reads a whole asset as UTF-8 text.
async fn read_text(reader: &mut dyn Reader) -> Result<String, PlantFileError> {
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .await
        .map_err(PlantFileError::Io)?;
    String::from_utf8(bytes).map_err(|error| {
        PlantFileError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    })
}

/// Loads `.plant.yml` files as [`PlantRecipeAsset`]s.
///
/// Registered by [`PlantFilePlugin`]. The asset key is the filename without
/// the `.plant.yml` extension.
#[derive(Debug, Default, TypePath)]
pub struct PlantParamsLoader;

impl AssetLoader for PlantParamsLoader {
    type Asset = PlantRecipeAsset;
    type Settings = ();
    type Error = PlantFileError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<PlantRecipeAsset, PlantFileError> {
        let text = read_text(reader).await?;
        PlantRecipe::from_yaml(&file_key(load_context, ".plant.yml"), &text).map(PlantRecipeAsset)
    }

    fn extensions(&self) -> &[&str] {
        &["plant.yml"]
    }
}

/// Loads `.ecotope.yml` files as [`CoverAsset`]s.
///
/// Registered by [`PlantFilePlugin`]. The asset key is the filename without
/// the `.ecotope.yml` extension.
#[derive(Debug, Default, TypePath)]
pub struct CoverLoader;

impl AssetLoader for CoverLoader {
    type Asset = CoverAsset;
    type Settings = ();
    type Error = PlantFileError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<CoverAsset, PlantFileError> {
        let text = read_text(reader).await?;
        CompiledCover::from_yaml(&file_key(load_context, ".ecotope.yml"), &text)
            .map(CoverAsset)
            .map_err(|error| {
                PlantFileError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
            })
    }

    fn extensions(&self) -> &[&str] {
        &["ecotope.yml"]
    }
}

/// Loads plant and Ecotope files and provides the built-in recipe assets.
///
/// Part of [`PlantPlugins`](crate::PlantPlugins); requires
/// [`PlantPlugin`](crate::PlantPlugin).
///
/// Every recipe is an asset of the `embedded` source, whatever the game's own
/// asset folder holds, so a game can load one by path, to use as it is or to
/// copy. A [`CoverAsset`] provides a compiled layer to copy
/// onto a [`PlantCover`](crate::PlantCover) once it has loaded. Keep watching for asset changes and
/// copy the settings again if the field should follow live file edits:
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use procgena_plant_bevy::prelude::*;
/// #[derive(Resource)]
/// struct Loading(Handle<CoverAsset>);
///
/// fn load(mut commands: Commands, assets: Res<AssetServer>) {
///     let recipe =
///         assets.load("embedded://procgena_plant/ecotopes/summer_tall.ecotope.yml");
///     commands.insert_resource(Loading(recipe));
/// }
///
/// fn spawn(
///     mut commands: Commands,
///     loading: Res<Loading>,
///     recipes: Res<Assets<CoverAsset>>,
/// ) {
///     if let Some(CoverAsset(recipe)) = recipes.get(&loading.0) {
///         commands.spawn(PlantCover::from_recipe(recipe, Vec2::splat(64.0)));
///         commands.remove_resource::<Loading>();
///     }
/// }
/// ```
///
/// The file names are the recipes' keys:
/// `embedded://procgena_plant/ecotopes/meadow.ecotope.yml` and
/// `embedded://procgena_plant/plants/fern.plant.yml`, for example.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlantFilePlugin;

impl Plugin for PlantFilePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset_loader::<PlantParamsLoader>()
            .init_asset_loader::<CoverLoader>();
        if let Some(registry) = app.world().get_resource::<EmbeddedAssetRegistry>() {
            // Generated from the recipes, so an embedded recipe cannot drift
            // from its constant.
            for recipe in PlantRecipe::all() {
                let path = format!("procgena_plant/plants/{}.plant.yml", recipe.key);
                registry.insert_asset(
                    PathBuf::new(),
                    Path::new(&path),
                    recipe.to_yaml(None).into_bytes(),
                );
            }
            for recipe in CompiledCover::all() {
                let path = format!("procgena_plant/ecotopes/{}.ecotope.yml", recipe.key);
                registry.insert_asset(
                    PathBuf::new(),
                    Path::new(&path),
                    procgena_biome::EcotopeRecipe::named(&recipe.key)
                        .expect("catalogue entry")
                        .to_file(None)
                        .into_bytes(),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
