//! The built-in recipes this tool compares, and how one copy of each is
//! placed.

use bevy::math::Affine3A;
use bevy::prelude::*;
use procgena_biome::{Asset, AssetOptions};
use procgena_core::CopyAddress;
use procgena_flora_bevy::FloraBatch;
use procgena_stone_bevy::{PooledStone, StonePool};

/// One recipe to compare: its asset kind and its built-in name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    /// The asset kind, as an Ecotope file names it: `flora` or `stone`.
    pub kind: &'static str,
    /// The built-in recipe's name, such as `tg_english_oak`.
    pub name: &'static str,
}

/// Every subject, in the order they are run. This is the only place that
/// names built-in recipes.
pub fn subjects() -> Vec<Subject> {
    [
        ("flora", "tg_english_oak"),
        ("flora", "tg_douglas_fir"),
        ("stone", "lichen_boulder"),
    ]
    .into_iter()
    .map(|(kind, name)| Subject { kind, name })
    .collect()
}

impl Subject {
    /// Spawns exactly one copy of the subject at the World origin, and
    /// returns the entity to despawn when done with it.
    ///
    /// # Errors
    ///
    /// Returns a message when the recipe is unknown or its kind is not one
    /// this tool can place.
    pub fn spawn(self, world: &mut World) -> Result<Entity, String> {
        let asset = Asset::new(self.kind, self.name.into())
            .map_err(|e| format!("{} {}: {e}", self.kind, self.name))?;
        match asset.options() {
            AssetOptions::Flora(options) => Ok(world
                .spawn(FloraBatch {
                    specimen: options.specimen_id(options.default_seed, 0),
                    options: options.clone(),
                    copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)],
                })
                .id()),
            AssetOptions::Stone(options) => {
                let pool = world
                    .resource_mut::<Assets<StonePool>>()
                    .add(StonePool::new(options.clone(), 1));
                Ok(world.spawn(PooledStone { pool, variant: 0 }).id())
            }
            _ => Err(format!(
                "{} {}: only flora and stone can be compared so far",
                self.kind, self.name
            )),
        }
    }
}
