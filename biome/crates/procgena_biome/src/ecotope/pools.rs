//! The number of different specimens each recipe has across several Ecotopes.
use super::{Asset, AssetOptions, Ecotope};
use crate::Biome;
use procgena_core::PoolId;
use procgena_plant::PlantParams;
use std::{borrow::Cow, collections::BTreeMap};

/// How many different specimens of each recipe a World shows.
///
/// Entries with the same recipe share one pool of specimens. Each entry asks
/// for a number of them with its [`variants`](crate::Distribution::variants),
/// and the pool holds the largest number that any entry asks for. All of the
/// entries then draw from the whole pool.
///
/// Placing a single Ecotope or Biome, or making a World, already sizes its
/// pools this way. To place several Ecotopes together with
/// [`place_layers`](crate::place_layers) or
/// [`place_coverage`](crate::place_coverage), or to make a
/// [`BlendedLand`](crate::BlendedLand), make the sizes from everything that
/// can grow there and pass on what [`ecotope`](Self::ecotope) or
/// [`biome`](Self::biome) returns. If you leave some out, copies can change
/// specimen when those are placed too.
#[derive(Clone, Debug, Default)]
pub struct PoolSizes {
    pools: BTreeMap<PoolId, u32>,
    /// Plants have no pool id, so their settings are compared, without the
    /// seed.
    plants: Vec<(Box<PlantParams>, u32)>,
}

/// Which pool an asset's specimens belong to.
enum Pool {
    Id(PoolId),
    Plant(Box<PlantParams>),
}

impl Pool {
    fn of(asset: &Asset) -> Self {
        match asset.options() {
            AssetOptions::Flora(o) => Self::Id(o.pool_id()),
            AssetOptions::Stone(o) => Self::Id(o.pool_id()),
            AssetOptions::Mushroom(o) => Self::Id(o.pool()),
            AssetOptions::Deadwood(o) => Self::Id(o.pool_id()),
            AssetOptions::Plant(o) => Self::Plant(Box::new(PlantParams {
                default_seed: 0,
                ..*o
            })),
        }
    }
}

impl PoolSizes {
    /// The sizes that `ecotopes` need together, in any order. An entry whose
    /// number of variants isn't valid is left out.
    pub fn of<'a>(ecotopes: impl IntoIterator<Item = &'a Ecotope>) -> Self {
        let mut sizes = Self::default();
        let layers = ecotopes.into_iter().flat_map(|e| e.layers.values());
        for entry in layers.flat_map(|layer| layer.entries.values()) {
            let wanted = entry.placement.variants;
            if !Ecotope::VARIANTS.contains(&wanted) {
                continue;
            }

            // Keep the largest number any entry asks for.
            let size = match Pool::of(&entry.asset) {
                Pool::Id(id) => sizes.pools.entry(id).or_default(),
                Pool::Plant(plant) => {
                    let known = sizes.plants.iter().position(|(p, _)| *p == plant);
                    let index = known.unwrap_or_else(|| {
                        sizes.plants.push((plant, 0));
                        sizes.plants.len() - 1
                    });
                    &mut sizes.plants[index].1
                }
            };
            *size = wanted.max(*size);
        }
        sizes
    }

    /// The sizes that every Ecotope of `biomes` needs together, in any order.
    pub fn of_biomes<'a>(biomes: impl IntoIterator<Item = &'a Biome>) -> Self {
        let rules = biomes.into_iter().flat_map(|b| &b.ecotope_rules);
        Self::of(rules.map(|rule| &rule.ecotope))
    }

    /// `ecotope`, with the number of variants of each entry raised to the
    /// size of its pool. A number that isn't valid stays as it is, so
    /// placing the Ecotope still fails.
    pub fn ecotope<'e>(&self, ecotope: &'e Ecotope) -> Cow<'e, Ecotope> {
        let mut result = Cow::Borrowed(ecotope);
        for (key, layer) in &ecotope.layers {
            for (name, entry) in &layer.entries {
                let wanted = entry.placement.variants;
                let size = self.size(&entry.asset);
                if size <= wanted || !Ecotope::VARIANTS.contains(&wanted) {
                    continue;
                }
                let layers = &mut result.to_mut().layers;
                let entries = layers.get_mut(key).map(|layer| &mut layer.entries);
                if let Some(entry) = entries.and_then(|entries| entries.get_mut(name)) {
                    entry.placement.variants = size;
                }
            }
        }
        result
    }

    /// `biome`, with every Ecotope as [`ecotope`](Self::ecotope) returns it.
    pub fn biome<'b>(&self, biome: &'b Biome) -> Cow<'b, Biome> {
        let mut result = Cow::Borrowed(biome);
        for (index, rule) in biome.ecotope_rules.iter().enumerate() {
            if let Cow::Owned(ecotope) = self.ecotope(&rule.ecotope) {
                result.to_mut().ecotope_rules[index].ecotope = ecotope;
            }
        }
        result
    }

    /// The size of the pool of `asset`, or 0 if no entry named it.
    fn size(&self, asset: &Asset) -> u32 {
        match Pool::of(asset) {
            Pool::Id(id) => self.pools.get(&id).copied().unwrap_or(0),
            Pool::Plant(plant) => {
                let known = self.plants.iter().find(|(p, _)| *p == plant);
                known.map_or(0, |&(_, size)| size)
            }
        }
    }
}
