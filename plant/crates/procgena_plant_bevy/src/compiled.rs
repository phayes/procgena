//! Ecotope cover layers prepared for the plant renderer.
use std::{borrow::Cow, fmt};

use bevy::reflect::Reflect;
use procgena_biome::{Algorithm, AssetOptions, EcotopeRecipe};
use procgena_core::library::{Layer, Library, Reference};
use procgena_core::recipe::{Recipe, RecipeFileError};
use procgena_plant::{CoverBuffer, CoverEntry};

/// GPU input for one Ecotope layer, with metadata for the inspector.
///
/// Get one from an Ecotope in a recipe library with [`named`](Self::named)
/// or [`all`](Self::all), from a layer of an Ecotope you hold with
/// [`from_layer`](Self::from_layer), or from an `.ecotope.yml` file loaded
/// as a [`CoverAsset`](crate::CoverAsset). In a Bevy app, the library is
/// the [`AssetLibrary`](procgena_core_bevy::AssetLibrary) resource.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub struct CompiledCover {
    /// Source Ecotope key.
    pub key: Cow<'static, str>,
    /// Display name.
    pub name: Cow<'static, str>,
    /// Description from the Ecotope file.
    pub description: Cow<'static, str>,
    /// Catalogue group.
    pub group: Cow<'static, str>,
    /// Plant parameters in stable entry key order.
    pub buffer: CoverBuffer,
}

impl CompiledCover {
    /// Resolve the plants of a keyed layer in a possibly mixed Ecotope.
    ///
    /// # Errors
    /// Fails for an invalid Ecotope, a missing or non-cover layer, or a
    /// mix that cannot be rendered by one field, such as different slope limits.
    pub fn from_layer(recipe: &EcotopeRecipe, layer_key: &str) -> Result<Self, String> {
        let ecotope = &recipe.ecotope;
        ecotope.validate()?;
        let layer = ecotope
            .layers
            .iter()
            .find(|(k, _)| k.as_str() == layer_key)
            .ok_or_else(|| format!("missing layer {layer_key}"))?
            .1;
        if layer.algorithm != Algorithm::Cover {
            return Err(format!("{layer_key} is not plant cover"));
        }
        let mut buffer = CoverBuffer {
            default_seed: ecotope.default_seed,
            ..Default::default()
        };
        if let Some(look) = layer.appearance {
            buffer.wind_scale = look.wind_scale;
            buffer.toon_bands = look.toon_bands;
            buffer.variation = look.variation;
            buffer.ground_tint = look.ground_tint;
        }
        let mut plants = Vec::with_capacity(layer.entries.len());
        for (key, entry) in &layer.entries {
            let AssetOptions::Plant(plant) = entry.asset.options() else {
                return Err(format!("{layer_key}.{key} is not a plant"));
            };
            let p = &entry.placement;
            if !plants.is_empty() && buffer.max_slope != p.max_slope {
                return Err(format!(
                    "{layer_key}: the GPU cover pass needs one slope limit"
                ));
            }
            buffer.max_slope = p.max_slope;
            // A specimen may have no suggested density. The Ecotope still
            // decides how many copies to place, including for that specimen.
            let mut plant = *plant;
            if plant.density == 0. {
                plant.density = p.density;
            }
            let scale = if p.density == 0. {
                0.
            } else {
                p.density / plant.density
            };
            plants.push(CoverEntry::new(plant).scaled(scale).clustered(p.clustering));
        }
        buffer.plants = plants.into();
        buffer.validate().map_err(|e| e.to_string())?;
        Ok(Self {
            key: recipe.key.clone(),
            name: recipe.name.clone(),
            description: recipe.description.clone(),
            group: recipe.group.clone(),
            buffer,
        })
    }

    fn single(recipe: &EcotopeRecipe) -> Result<Self, String> {
        let mut layers = recipe.ecotope.layers.keys();
        match (layers.next(),layers.next()){
            (Some(key),None)=>Self::from_layer(recipe,key.as_str()),
            _=>Err("Expected a single plant layer. Select a layer explicitly with CompiledCover::from_layer".into())
        }
    }

    /// The cover of `recipe`, the Ecotope `key`.
    fn compile(key: &str, recipe: &EcotopeRecipe) -> Result<Self, CoverError> {
        Self::single(recipe).map_err(|message| CoverError::Compile {
            key: key.to_owned(),
            message,
        })
    }

    /// Reads the text of an Ecotope file named `key` as a cover, looking
    /// the recipes it names up in `library` as a project file's are.
    pub(crate) fn read(library: &Library, key: &str, text: &str) -> Result<Self, CoverError> {
        let recipe =
            library
                .read::<EcotopeRecipe>(key, text)
                .map_err(|error| CoverError::Read {
                    key: key.to_owned(),
                    error,
                })?;
        Self::compile(key, &recipe)
    }

    /// Every Ecotope in `library` that is one plant cover layer, compiled:
    /// the project's first, then the built-in ones, each sorted by group,
    /// then by name. A project Ecotope with the key of a built-in one comes
    /// before it.
    ///
    /// An Ecotope with other layers, or more than one, isn't a cover and is
    /// left out. An `Err` names an Ecotope that couldn't be read, so it
    /// can't be told whether it is a cover, or one that is a cover layer
    /// but can't be drawn as one field ([`CoverError::Compile`]).
    ///
    /// Each call reads and compiles them again; keep the covers you use.
    /// `library` must know Ecotopes and the kinds they name, as
    /// [`procgena_biome::register`] adds them.
    pub fn all(library: &Library) -> impl Iterator<Item = Result<Self, CoverError>> + '_ {
        library
            .entries(EcotopeRecipe::KIND)
            .into_iter()
            .filter_map(move |entry| {
                let reference = match library.namespace(entry.layer) {
                    Some(namespace) => Reference::qualified(namespace, &entry.key),
                    None => entry.key.clone(),
                };
                let recipe = match library.resolve_from::<EcotopeRecipe>(&reference, Layer::Project)
                {
                    Ok(recipe) => recipe,
                    Err(error) => {
                        return Some(Err(CoverError::Read {
                            key: entry.key,
                            error,
                        }));
                    }
                };
                is_cover(&recipe).then(|| Self::compile(&entry.key, &recipe))
            })
    }

    /// The cover that the single-layer Ecotope `key` in `library` compiles
    /// to: the project's Ecotope of that key if it has one, otherwise the
    /// built-in one. `key` may also be a reference such as
    /// `builtin:meadow`.
    ///
    /// Each call reads and compiles it again; keep the cover you use.
    /// `library` must know Ecotopes and the kinds they name, as
    /// [`procgena_biome::register`] adds them.
    ///
    /// # Errors
    ///
    /// [`CoverError::Read`] when no Ecotope has that key or it can't be
    /// read, and [`CoverError::Compile`] when it isn't one plant cover
    /// layer that can be drawn as one field.
    pub fn named(library: &Library, key: &str) -> Result<Self, CoverError> {
        let recipe = library
            .resolve_from::<EcotopeRecipe>(key, Layer::Project)
            .map_err(|error| CoverError::Read {
                key: key.to_owned(),
                error,
            })?;
        Self::compile(key, &recipe)
    }
}

/// Whether `recipe` has exactly one layer, a plant cover layer.
pub(crate) fn is_cover(recipe: &EcotopeRecipe) -> bool {
    let mut layers = recipe.ecotope.layers.values();
    matches!(
        (layers.next(), layers.next()),
        (Some(layer), None) if layer.algorithm == Algorithm::Cover
    )
}

/// Why an Ecotope in a library gave no [`CompiledCover`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverError {
    /// The Ecotope `key` couldn't be found or read, or a recipe it names
    /// couldn't be.
    Read {
        /// The Ecotope's key, or the reference it was asked for by.
        key: String,
        /// What went wrong.
        error: RecipeFileError,
    },
    /// The Ecotope `key` was read, but isn't one plant cover layer that
    /// can be drawn as one field, for example because its plants have
    /// different slope limits.
    Compile {
        /// The Ecotope's key, or the reference it was asked for by.
        key: String,
        /// What is wrong with it.
        message: String,
    },
}

impl fmt::Display for CoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { key, error } => write!(f, "Ecotope {key} couldn't be read: {error}"),
            Self::Compile { key, message } => {
                write!(f, "Ecotope {key} isn't a plant cover: {message}")
            }
        }
    }
}

impl std::error::Error for CoverError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{cover, covers, library};

    /// The built-in library with `files`, `(kind, key, text)`, as the
    /// project's recipes.
    fn with_project(files: &[(&'static str, &str, &str)]) -> Library {
        let mut library = library().clone();
        for (kind, key, text) in files {
            library.add(kind, key, text, None).unwrap();
        }
        library
    }

    #[test]
    fn compiled_field_keeps_density_and_authored_plant_order() {
        assert_eq!(covers().len(), 40);
        let f = &cover("forest_ferns").buffer;
        assert!((f.density() - 28.).abs() < 0.0001);
        assert_eq!(f.plants.len(), 3);
        assert!((f.plants[0].density() - 1.68).abs() < 0.0001);
        assert!((f.plants[2].density() - 20.72).abs() < 0.0001);
    }
    #[test]
    fn keyed_layer_compiles_with_explicit_density_and_slope() {
        let recipe: EcotopeRecipe = library()
            .read(
                "bank",
                r"
ecotope:
  default_seed: 93
  layers:
    rocks:
      priority: 7
      algorithm: points
      entries:
        stones: {stone: river_stone, density: 0.01}
    herbs:
      priority: 6
      algorithm: cover
      entries:
        fern: {plant: {base: fern, density: 0}, density: 2.5, max_slope: 31}
",
            )
            .unwrap();
        let compiled = CompiledCover::from_layer(&recipe, "herbs").unwrap();
        assert_eq!(compiled.buffer.default_seed, 93);
        assert_eq!(compiled.buffer.density(), 2.5);
        assert_eq!(compiled.buffer.max_slope, 31.);
        assert!(CompiledCover::from_layer(&recipe, "rocks").is_err());
        assert!(CompiledCover::from_layer(&recipe, "missing").is_err());
    }

    #[test]
    fn loader_requires_an_unambiguous_plant_layer() {
        assert!(
            CompiledCover::single(
                &library()
                    .resolve::<EcotopeRecipe>("pine_forest_floor")
                    .unwrap()
            )
            .is_err()
        );
        assert!(
            CompiledCover::single(&library().resolve::<EcotopeRecipe>("pine_stand").unwrap())
                .is_err()
        );
    }

    /// A one-layer cover file whose only plant is `plant`, at `slope`.
    fn cover_file(plant: &str, slope: f32) -> String {
        format!(
            "ecotope:
  layers:
    grass:
      priority: 1
      algorithm: cover
      entries:
        a: {{plant: {plant}, density: 10.0, max_slope: {slope}}}
"
        )
    }

    #[test]
    fn a_projects_cover_and_plants_come_before_the_built_in_ones() {
        let library = with_project(&[
            (
                "plant",
                "meadow_grass",
                "base: meadow_grass\nplant:\n  width: 0.031\n",
            ),
            ("ecotope", "meadow", &cover_file("meadow_grass", 40.0)),
        ]);

        // `named` gives the project's cover, built from the project's plant,
        // and a qualified reference still reaches the built-in one.
        let project = CompiledCover::named(&library, "meadow").unwrap();
        assert_eq!(project.buffer.max_slope, 40.0);
        assert_eq!(project.buffer.plants[0].plant.width, 0.031);
        assert_eq!(
            CompiledCover::named(&library, "builtin:meadow").unwrap(),
            cover("meadow")
        );

        // `all` lists the project's cover first, then every built-in one.
        let all: Vec<CompiledCover> = CompiledCover::all(&library)
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(all.len(), 41);
        assert_eq!(all[0], project);
        assert!(all[1..].contains(&cover("meadow")));
    }

    #[test]
    fn all_leaves_out_what_isnt_a_cover_and_names_what_cant_be_read() {
        let library = with_project(&[
            (
                "ecotope",
                "missing_plant",
                &cover_file("no_such_plant", 90.0),
            ),
            (
                "ecotope",
                "two_slopes",
                "ecotope:
  layers:
    grass:
      priority: 1
      algorithm: cover
      entries:
        a: {plant: meadow_grass, density: 10.0, max_slope: 30.0}
        b: {plant: meadow_grass, density: 10.0, max_slope: 60.0}
",
            ),
            (
                "ecotope",
                "stones",
                "ecotope:
  layers:
    rocks:
      priority: 1
      algorithm: points
      entries:
        a: {stone: river_stone, density: 0.01}
",
            ),
        ]);
        let mut errors: Vec<CoverError> = CompiledCover::all(&library)
            .filter_map(Result::err)
            .collect();
        errors.sort_by_key(ToString::to_string);
        assert!(
            matches!(
                &errors[..],
                [
                    CoverError::Read { key: missing_plant, .. },
                    CoverError::Compile { key: two_slopes, .. },
                ] if missing_plant == "missing_plant" && two_slopes == "two_slopes"
            ),
            "{errors:?}"
        );
        // The Ecotope of stones isn't a cover, so isn't listed at all.
        assert_eq!(CompiledCover::all(&library).count(), 40 + 2);
    }

    #[test]
    fn named_says_why_an_ecotope_gives_no_cover() {
        assert!(matches!(
            CompiledCover::named(library(), "no_such_ecotope"),
            Err(CoverError::Read { key, error: RecipeFileError::UnknownRecipe { .. } })
                if key == "no_such_ecotope"
        ));
        assert!(matches!(
            CompiledCover::named(library(), "pine_forest_floor"),
            Err(CoverError::Compile { key, .. }) if key == "pine_forest_floor"
        ));
    }

    #[test]
    fn a_file_read_as_a_cover_sees_the_projects_plants() {
        let library = with_project(&[(
            "plant",
            "meadow_grass",
            "base: meadow_grass\nplant:\n  width: 0.031\n",
        )]);
        let read =
            CompiledCover::read(&library, "my_meadow", &cover_file("meadow_grass", 90.0)).unwrap();
        assert_eq!(read.key, "my_meadow");
        assert_eq!(read.buffer.plants[0].plant.width, 0.031);
    }
}
