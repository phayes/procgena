//! Load plant and Ecotope files as assets, so a game can change the grass's
//! look without rebuilding.
//!
//! `.plant.yml` and `.ecotope.yml` files load as [`PlantRecipeAsset`]
//! and [`CoverAsset`] assets. Bevy's `file_watcher` feature
//! reloads them when files change; copy the updated settings to the
//! `PlantCover` component to show the changes. The recipes a file names
//! are looked up in the app's [`AssetLibrary`].

use std::path::{Path, PathBuf};

use bevy::app::{App, Plugin};
use bevy::asset::io::Reader;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::{Asset, AssetApp, AssetLoader, LoadContext};
use bevy::log::warn;
use bevy::reflect::{Reflect, TypePath};
use procgena_biome::EcotopeRecipe;
use procgena_core::library::{BUILTIN, Layer, Library, Reference};
use procgena_core::recipe::Recipe;
use procgena_core_bevy::{AssetLibrary, LoaderLibrary};

use crate::compiled::is_cover;
use crate::{CompiledCover, CoverError, PlantFileError, PlantRecipe};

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
/// the `.plant.yml` extension. A file's `base` is looked up in the app's
/// [`AssetLibrary`] as a project file's is: the project's plant of that key
/// first. A load sees the library as described on [`LoaderLibrary`].
#[derive(Debug, TypePath)]
pub struct PlantParamsLoader {
    library: LoaderLibrary,
}

impl PlantParamsLoader {
    /// A loader that looks recipes up in `library`, which
    /// [`AssetLibrary::loader_library`] gives.
    #[must_use]
    pub fn new(library: LoaderLibrary) -> Self {
        Self { library }
    }
}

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
        let key = file_key(load_context, ".plant.yml");
        self.library
            .get()
            .read::<PlantRecipe>(&key, &text)
            .map(PlantRecipeAsset)
            .map_err(PlantFileError::File)
    }

    fn extensions(&self) -> &[&str] {
        &["plant.yml"]
    }
}

/// Loads `.ecotope.yml` files as [`CoverAsset`]s.
///
/// Registered by [`PlantFilePlugin`]. The asset key is the filename without
/// the `.ecotope.yml` extension. The file must hold one plant cover layer.
///
/// The plants and other recipes a file names are looked up in the app's
/// [`AssetLibrary`] as a project file's are: a plain key such as
/// `meadow_grass` finds the project's plant first, and `builtin:meadow_grass`
/// always finds the built-in one, as the embedded built-in files write
/// them. A load sees the library as described on [`LoaderLibrary`].
#[derive(Debug, TypePath)]
pub struct CoverLoader {
    library: LoaderLibrary,
}

impl CoverLoader {
    /// A loader that looks recipes up in `library`, which
    /// [`AssetLibrary::loader_library`] gives.
    #[must_use]
    pub fn new(library: LoaderLibrary) -> Self {
        Self { library }
    }
}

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
        let key = file_key(load_context, ".ecotope.yml");
        CompiledCover::read(&self.library.get(), &key, &text)
            .map(CoverAsset)
            .map_err(|error| match error {
                CoverError::Read { error, .. } => PlantFileError::File(error),
                compile @ CoverError::Compile { .. } => PlantFileError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    compile,
                )),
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
/// `embedded://procgena_plant/plants/fern.plant.yml`, for example. The
/// files are the built-in plants, and the built-in Ecotopes that are one
/// plant cover layer, of the app's [`AssetLibrary`] when the plugin is
/// added.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlantFilePlugin;

impl Plugin for PlantFilePlugin {
    fn build(&self, app: &mut App) {
        crate::register_kinds(app);
        let library = AssetLibrary::loader_library(app);
        app.register_asset_loader(PlantParamsLoader::new(library.clone()))
            .register_asset_loader(CoverLoader::new(library));
        let world = app.world();
        if let Some(registry) = world.get_resource::<EmbeddedAssetRegistry>() {
            for (path, text) in builtin_files(world.resource::<AssetLibrary>()) {
                registry.insert_asset(PathBuf::new(), Path::new(&path), text.into_bytes());
            }
        }
    }
}

/// The embedded paths and texts of the files of `library`'s built-in
/// plants, and of its built-in Ecotopes that are one plant cover layer. A
/// recipe that can't be read is left out with a warning.
fn builtin_files(library: &Library) -> Vec<(String, String)> {
    let mut files = Vec::new();
    let mut embed = |path: String, text: String| files.push((path, text));
    let builtin = |kind| {
        library
            .entries(kind)
            .into_iter()
            .filter(|entry| entry.layer == Layer::BuiltIn)
            .map(|entry| (Reference::qualified(BUILTIN, &entry.key), entry.key))
    };

    // Plants.
    for (reference, key) in builtin(PlantRecipe::KIND) {
        match library.resolve::<PlantRecipe>(&reference) {
            Ok(recipe) => embed(
                format!("procgena_plant/plants/{key}.plant.yml"),
                recipe.to_yaml(None),
            ),
            Err(error) => warn!("procgena_plant: built-in plant {key} isn't embedded: {error}"),
        }
    }

    // Ecotopes that are covers. Reading one in full reads every recipe it
    // names, so those whose own settings rule them out are skipped first.
    for (reference, key) in builtin(EcotopeRecipe::KIND) {
        if clearly_not_a_cover(library, &reference) {
            continue;
        }
        match library.resolve::<EcotopeRecipe>(&reference) {
            Ok(recipe) if is_cover(&recipe) => embed(
                format!("procgena_plant/ecotopes/{key}.ecotope.yml"),
                recipe.to_file(None),
            ),
            Ok(_) => {}
            Err(error) => warn!("procgena_plant: built-in Ecotope {key} isn't embedded: {error}"),
        }
    }
    files
}

/// Whether the settings the Ecotope `reference`'s file gives, without the
/// recipes they name, show it isn't a cover: it has a number of layers
/// other than one, or one layer whose `algorithm` is written and isn't
/// `cover`. `false` when anything is missing, unexpected or unreadable, so
/// [`is_cover`] decides those.
fn clearly_not_a_cover(library: &Library, reference: &str) -> bool {
    let Ok(settings) = library.unlinked_settings(EcotopeRecipe::KIND, reference) else {
        return false;
    };
    let Some(layers) = settings.get("layers").and_then(|layers| layers.as_object()) else {
        return false;
    };
    let mut layers = layers.values();
    match (layers.next(), layers.next()) {
        (Some(layer), None) => layer
            .get("algorithm")
            .and_then(|algorithm| algorithm.as_str())
            .is_some_and(|algorithm| algorithm != "cover"),
        _ => true,
    }
}

#[cfg(test)]
mod tests;
