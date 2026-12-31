//! Ecotopes own the distribution of assets and the order in which they compete.
pub(crate) mod file;
mod placement;
mod pools;
mod recipes;

pub use placement::*;
pub use pools::PoolSizes;
use procgena_core::ChildKey;
pub use recipes::EcotopeRecipe;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ecotope {
    pub default_seed: u32,
    #[serde(with = "file::keyed")]
    pub layers: BTreeMap<ChildKey, Layer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Algorithm {
    Points,
    Cover,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub algorithm: Algorithm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<CoverAppearance>,
    pub priority: u32,
    #[serde(default)]
    pub placement_level: u8,
    #[serde(default)]
    pub clearance: f32,
    /// Fixed metres per candidate cell. Density edits never resize the grid.
    #[serde(default = "default_cell")]
    pub cell: f32,
    #[serde(with = "file::keyed")]
    pub entries: BTreeMap<ChildKey, Entry>,
}
fn default_cell() -> f32 {
    0.5
}

/// Wind and shading shared by the plants in one cover layer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverAppearance {
    pub wind_scale: f32,
    pub toon_bands: u32,
    pub variation: procgena_plant::PlantVariation,
    pub ground_tint: procgena_plant::GroundTint,
}

/// The seed and distribution belong to the layer. Each entry supplies one asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub asset: Asset,
    pub placement: Distribution,
}

impl Entry {
    /// Convert authored crown density to whole specimens before the occupancy
    /// and species draws, so mixed layers preserve each species' root density.
    pub fn instance_density(&self) -> f32 {
        match self.asset.options() {
            AssetOptions::Plant(plant) => self.placement.density / plant.crowns_per_clump as f32,
            _ => self.placement.density,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distribution {
    /// Crowns per square metre for cover, instances per square metre for points.
    pub density: f32,
    /// The fewest different specimens the copies draw from, from 1 to 32.
    ///
    /// Entries with the same recipe share their specimens, and all of them
    /// draw from as many as the entry that asks for the most: see
    /// [`PoolSizes`]. After a change to that number, copies keep their
    /// specimen unless its slot is gone or they draw one of the new ones.
    #[serde(default = "one_variant")]
    pub variants: u32,
    #[serde(default)]
    pub spacing: f32,
    #[serde(default = "vertical")]
    pub max_slope: f32,
    /// Fraction of the ground tilt applied before random lean.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub conform: f32,
    /// Maximum random lean in degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lean: f32,
    /// Distance below the sampled surface in metres.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sink: f32,
    #[serde(default = "unit_size")]
    pub size: [f32; 2],
    /// Radius of the disc kept clear around a unit-scale instance, in metres.
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub clustering: f32,
    #[serde(default = "default_patch")]
    pub patch_size: f32,
}
fn is_zero(value: &f32) -> bool {
    *value == 0.
}
fn one_variant() -> u32 {
    1
}
fn vertical() -> f32 {
    90.
}
fn unit_size() -> [f32; 2] {
    [1., 1.]
}
fn default_patch() -> f32 {
    5.
}

/// The file spelling is kept independently of the resolved generator options.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    /// What the author wrote: a recipe reference, a map of changes, or
    /// both.
    source: serde_json::Value,
    options: Arc<AssetOptions>,
    /// Whether the asset was read from a link; it is written back as one.
    linked: bool,
}
#[derive(Debug, Clone, PartialEq)]
// Each asset already lives behind a shared pointer. Boxing individual
// variants would add a second allocation per asset.
#[allow(clippy::large_enum_variant)]
pub enum AssetOptions {
    Flora(procgena_flora::FloraOptions),
    Stone(procgena_stone::StoneOptions),
    Mushroom(procgena_mushroom::MushroomOptions),
    Deadwood(procgena_deadwood::DeadwoodOptions),
    Plant(procgena_plant::PlantParams),
}

pub type EcotopeError = String;

impl Ecotope {
    /// How many variants a valid entry can ask for.
    const VARIANTS: std::ops::RangeInclusive<u32> = 1..=32;

    pub fn order(&self) -> Vec<(&ChildKey, &Layer)> {
        let mut layers: Vec<_> = self.layers.iter().collect();
        layers.sort_by_key(|(_, l)| std::cmp::Reverse(l.priority));
        layers
    }

    pub fn validate(&self) -> Result<(), EcotopeError> {
        let mut priorities = BTreeSet::new();
        let mut salts = BTreeSet::new();
        for (key, layer) in &self.layers {
            if !salts.insert(key.salt()) {
                return Err(format!("Duplicate layer salt at {key}"));
            }
            if !priorities.insert(layer.priority) {
                return Err(format!("Duplicate priority {} at {key}", layer.priority));
            }
            if !(0.03125..=32.).contains(&layer.cell)
                || !(0.0..=32.).contains(&layer.clearance)
                || layer.placement_level > 15
            {
                return Err(format!(
                    "{key}: invalid cell size, clearance or placement level"
                ));
            }
            if layer.algorithm == Algorithm::Cover && layer.clearance != 0. {
                return Err(format!("{key}: cover leaves no clearance"));
            }
            if let Some(look) = layer.appearance
                && (layer.algorithm != Algorithm::Cover
                    || !look.wind_scale.is_finite()
                    || look.wind_scale < 0.)
            {
                return Err(format!("{key}: invalid cover appearance"));
            }
            let mut entries = BTreeSet::new();
            let mut total = 0.;
            for (name, e) in &layer.entries {
                if !entries.insert(name.salt()) {
                    return Err(format!("Duplicate entry salt at {key}.{name}"));
                }
                let p = &e.placement;
                if (layer.algorithm == Algorithm::Cover) != (e.asset.kind() == "plant") {
                    return Err(format!(
                        "{key}.{name}: cover requires plants and points requires solid assets"
                    ));
                }
                if !Self::VARIANTS.contains(&p.variants)
                    || !(0.0..=1024.).contains(&p.density)
                    || !(0.0..=64.).contains(&p.spacing)
                    || !(0.0..=90.).contains(&p.max_slope)
                    || !(0.0..=1.).contains(&p.conform)
                    || !(0.0..=90.).contains(&p.lean)
                    || !(0.0..=32.).contains(&p.sink)
                    || !(0.01..=20.).contains(&p.size[0])
                    || !(p.size[0]..=20.).contains(&p.size[1])
                    || !(0.0..=1.).contains(&p.clustering)
                    || !(0.05..=1024.).contains(&p.patch_size)
                    || !(0.0..=32.).contains(&(p.radius * p.size[1]))
                {
                    return Err(format!(
                        "{key}.{name}: invalid distribution, orientation or specimen count"
                    ));
                }
                if layer.algorithm == Algorithm::Cover
                    && (p.radius != 0.
                        || p.spacing != 0.
                        || p.conform != 0.
                        || p.lean != 0.
                        || p.sink != 0.)
                {
                    return Err(format!(
                        "{key}.{name}: cover cannot use point spacing, footprints or ground orientation"
                    ));
                }
                total += e.instance_density();
            }
            if total * placement::cell_metres(layer).powi(2) > 1.000001 {
                return Err(format!(
                    "{key}: density exceeds one candidate per cell. Reduce density or cell size"
                ));
            }
        }
        Ok(())
    }
}
