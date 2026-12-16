//! Ecotope cover layers prepared for the plant renderer.
use std::{borrow::Cow, sync::LazyLock};

use bevy::reflect::Reflect;
use procgena_biome::{Algorithm, AssetOptions, EcotopePreset};
use procgena_plant::{CoverBuffer, CoverEntry};

/// GPU input for one Ecotope layer, with metadata for the inspector.
/// The Ecotope catalogue and file loader are the source for all covers.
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
    pub fn from_layer(preset: &EcotopePreset, layer_key: &str) -> Result<Self, String> {
        let ecotope = &preset.ecotope;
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
            key: preset.key.clone(),
            name: preset.name.clone(),
            description: preset.description.clone(),
            group: preset.group.clone(),
            buffer,
        })
    }

    fn single(preset: &EcotopePreset) -> Result<Self, String> {
        let mut layers = preset.ecotope.layers.keys();
        match (layers.next(),layers.next()){
            (Some(key),None)=>Self::from_layer(preset,key.as_str()),
            _=>Err("Expected a single plant layer. Select a layer explicitly with CompiledCover::from_layer".into())
        }
    }

    pub(crate) fn from_yaml(key: &str, text: &str) -> Result<Self, String> {
        Self::single(&EcotopePreset::from_yaml(key, text).map_err(|e| e.to_string())?)
    }

    /// Built-in Ecotopes that can be rendered as one GPU field.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        static COVERS: LazyLock<Vec<CompiledCover>> = LazyLock::new(|| {
            EcotopePreset::all()
                .filter(|p| {
                    p.ecotope.layers.len() == 1
                        && p.ecotope
                            .layers
                            .values()
                            .any(|l| l.algorithm == Algorithm::Cover)
                })
                .map(|p| CompiledCover::single(p).unwrap_or_else(|e| panic!("{}: {e}", p.key)))
                .collect()
        });
        COVERS.iter()
    }

    /// Look up a single-layer cover by its Ecotope key.
    #[must_use]
    pub fn named(key: &str) -> Option<&'static Self> {
        Self::all().find(|p| p.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiled_field_keeps_density_and_authored_plant_order() {
        assert_eq!(CompiledCover::all().count(), 40);
        let f = &CompiledCover::named("forest_ferns").unwrap().buffer;
        assert!((f.density() - 28.).abs() < 0.0001);
        assert_eq!(f.plants.len(), 3);
        assert!((f.plants[0].density() - 1.68).abs() < 0.0001);
        assert!((f.plants[2].density() - 20.72).abs() < 0.0001);
    }
    #[test]
    fn keyed_layer_compiles_with_explicit_density_and_slope() {
        let preset = EcotopePreset::from_yaml(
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
        let compiled = CompiledCover::from_layer(&preset, "herbs").unwrap();
        assert_eq!(compiled.buffer.default_seed, 93);
        assert_eq!(compiled.buffer.density(), 2.5);
        assert_eq!(compiled.buffer.max_slope, 31.);
        assert!(CompiledCover::from_layer(&preset, "rocks").is_err());
        assert!(CompiledCover::from_layer(&preset, "missing").is_err());
    }

    #[test]
    fn loader_requires_an_unambiguous_plant_layer() {
        assert!(CompiledCover::single(EcotopePreset::named("pine_forest_floor").unwrap()).is_err());
        assert!(CompiledCover::single(EcotopePreset::named("pine_stand").unwrap()).is_err());
    }
}
