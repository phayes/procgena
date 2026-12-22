//! Draw an Ecotope's authoritative instances. Each layer has one parent at the patch centre.
use bevy::prelude::*;
use procgena_biome::{AssetOptions, EcotopePlacement, GpuLayer, GpuPlacement};
use procgena_deadwood_bevy::DeadwoodParams;
use procgena_flora_bevy::{FloraBatch, FloraCopies};
use procgena_mushroom_bevy::MushroomParams;
#[cfg(not(feature = "gpu"))]
use procgena_stone_bevy::StoneParams;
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
/// Draws an Ecotope that is already placed. `copies` are those that
/// `placed` gives when [read](GpuPlacement::read).
///
/// `placed` must be on the renderer's GPU device, or its Flora isn't drawn
/// and a warning is logged. Call [`procgena_biome::set_placement_device`] with
/// the renderer's device before placing.
pub fn spawn_ecotope(
    commands: &mut Commands,
    placed: &GpuPlacement,
    copies: &EcotopePlacement,
) -> Entity {
    let root = commands.spawn(EcotopeRoot).id();
    for layer in placed.layers() {
        spawn_layer(commands, root, placed, layer, Some(copies));
    }
    root
}

/// Whether drawing `layer` needs its copies on the CPU, because it has some of
/// a kind that can't be drawn from the GPU's buffer yet.
fn needs_copies(layer: &GpuLayer) -> bool {
    let groups = &mut layer.groups();
    groups.any(|group| {
        let asset = &layer.settings().entries[&group.entry].asset;
        !matches!(asset.options(), AssetOptions::Flora(_))
    })
}

/// Draws one layer of `placed` under `parent`. `copies` must be given if
/// [`needs_copies`] says so.
fn spawn_layer(
    commands: &mut Commands,
    parent: Entity,
    placed: &GpuPlacement,
    layer: &GpuLayer,
    copies: Option<&EcotopePlacement>,
) -> Entity {
    let area = placed.area();
    let centre = area.centre.as_vec2();
    let holder = commands
        .spawn((
            EcotopeLayer {
                key: layer.key().to_string(),
                priority: layer.settings().priority,
            },
            Transform::from_xyz(centre.x, 0., centre.y),
            ChildOf(parent),
        ))
        .id();

    // Flora is drawn straight from the GPU's buffer.
    for group in layer.groups() {
        let asset = &layer.settings().entries[&group.entry].asset;
        if let (AssetOptions::Flora(options), Some(buffer)) = (asset.options(), layer.buffer()) {
            let seed = layer.specimen_seed(&group.entry);
            commands.spawn((
                FloraBatch {
                    options: options.clone(),
                    specimen: options.specimen_id(seed, group.variant),
                    copies: FloraCopies::Placed {
                        device: placed.device().clone(),
                        buffer: buffer.clone(),
                        copies: group.copies,
                    },
                },
                ChildOf(holder),
            ));
        }
    }

    // The other kinds are drawn from the copies on the CPU.
    let Some(layer) = copies.and_then(|copies| copies.get(layer.key().as_str())) else {
        return holder;
    };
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
        if let AssetOptions::Flora(_) = options {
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
