//! Draw an Ecotope's authoritative instances. Each layer has one parent at the patch centre.
use bevy::prelude::*;
use procgena_biome::{AssetOptions, EcotopePlacement, PlacedLayer, PlacementArea};
use procgena_deadwood_bevy::DeadwoodParams;
use procgena_flora_bevy::FloraBatch;
use procgena_mushroom_bevy::MushroomParams;
#[cfg(not(feature = "gpu"))]
use procgena_stone_bevy::StoneParams;
use procgena_tree_bevy::TreeParams;
mod cover;
mod ground;
mod placing;
#[cfg(feature = "gpu")]
mod stones;

pub use ground::{EcotopeGroundPatch, GroundPatch, ground_mesh, rolling_hills};
pub use placing::{
    EcotopeCopies, EcotopeFinished, EcotopeParams, EcotopePlacing, EcotopePlugin, EcotopeSummary,
    LayerSummary,
};

/// Marks the entity that holds an Ecotope drawn by [`spawn_ecotope`]. It
/// stands at the World origin and holds one [`EcotopeLayer`] child per
/// layer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct EcotopeRoot;

/// Groups all entries of a layer, including mixed kinds.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct EcotopeLayer {
    pub key: String,
    pub priority: u32,
}

/// Plant layers use the field renderer provided by `procgena_plant_bevy::PlantPlugins`.
/// Flora entries use procgena_flora_bevy::FloraPlugin.
/// Spawn a previously placed patch. The renderer never requests another placement.
pub fn spawn_ecotope(
    commands: &mut Commands,
    placed: &EcotopePlacement,
    area: PlacementArea,
) -> Entity {
    let root = commands.spawn(EcotopeRoot).id();
    for layer in placed.layers() {
        spawn_layer(commands, root, layer, area);
    }
    root
}

fn spawn_layer(
    commands: &mut Commands,
    parent: Entity,
    layer: &PlacedLayer,
    area: PlacementArea,
) -> Entity {
    let centre = area.centre.as_vec2();
    let holder = commands
        .spawn((
            EcotopeLayer {
                key: layer.key().to_string(),
                priority: layer.priority(),
            },
            Transform::from_xyz(centre.x, 0., centre.y),
            ChildOf(parent),
        ))
        .id();
    for (key, entry) in &layer.settings.entries {
        #[cfg(feature = "gpu")]
        if let AssetOptions::Stone(stone) = entry.asset.options() {
            let stones: Vec<_> = layer
                .copies()
                .iter()
                .filter(|c| c.entry == *key)
                .map(|c| (c.variant, Transform::from_matrix(Mat4::from(c.transform))))
                .collect();
            if !stones.is_empty() {
                commands.spawn((
                    stones::PooledClass {
                        pool: procgena_stone_bevy::StonePool {
                            options: stone.clone(),
                            variants: entry.placement.variants,
                            stretch_jitter: 0.,
                            world_seed: layer.specimen_seed(key),
                        },
                        stones,
                    },
                    ChildOf(holder),
                ));
            }
            continue;
        }
        let options = entry.asset.options();
        if let AssetOptions::Plant(plant) = options {
            cover::draw(commands, holder, area.size, layer, key, plant);
            continue;
        }
        if let AssetOptions::Flora(options) = options {
            let mut slots = std::collections::BTreeMap::new();
            for copy in layer.copies().iter().filter(|c| c.entry == *key) {
                slots
                    .entry(copy.variant)
                    .or_insert_with(Vec::new)
                    .push((copy.address, copy.transform));
            }
            let seed = layer.specimen_seed(key);
            for (slot, copies) in slots {
                commands.spawn((
                    FloraBatch {
                        options: options.clone(),
                        specimen: options.specimen_id(seed, slot),
                        copies,
                    },
                    ChildOf(holder),
                ));
            }
            continue;
        }
        for slot in 0..entry.placement.variants {
            let seed = layer.variant_seed(key, slot);
            let copies = layer
                .copies()
                .iter()
                .filter(|c| c.entry == *key && c.variant == slot);
            let transforms = copies.map(|c| Transform::from_matrix(Mat4::from(c.transform)));
            for transform in transforms {
                let mut child = commands.spawn((transform, ChildOf(holder)));
                match options {
                    AssetOptions::Tree(o) => {
                        let mut o = o.clone();
                        o.default_seed = seed as i32;
                        child.insert(TreeParams::new(o));
                    }
                    AssetOptions::Deadwood(o) => {
                        let mut o = o.clone();
                        o.default_seed = seed;
                        child.insert(DeadwoodParams::new(o));
                    }
                    AssetOptions::Mushroom(o) => {
                        let mut o = o.clone();
                        o.default_seed = seed;
                        child.insert(MushroomParams::new(o));
                    }
                    #[cfg(not(feature = "gpu"))]
                    AssetOptions::Stone(o) => {
                        child.insert(StoneParams::new(o.variant(
                            layer.specimen_seed(key),
                            slot,
                            0.,
                        )));
                    }
                    #[cfg(feature = "gpu")]
                    AssetOptions::Stone(_) => unreachable!(),
                    AssetOptions::Plant(_) | AssetOptions::Flora(_) => unreachable!(),
                }
            }
        }
    }
    holder
}
