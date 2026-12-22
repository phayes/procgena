//! Draw an Ecotope's authoritative instances. Each layer has one parent at the patch centre.
use std::sync::Arc;

use bevy::prelude::*;
use procgena_biome::{AssetOptions, EcotopePlacement, GpuLayer, GpuPlacement};
use procgena_core::ChildKey;
use procgena_core_bevy::instanced::PlacedBuffer;
use procgena_deadwood_bevy::DeadwoodPlacedParams;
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
/// `placed` must be on the renderer's GPU device, or its Flora, dead wood and
/// pooled stones aren't drawn and a warning is logged. Call [`procgena_biome::set_placement_device`] with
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
        match asset.options() {
            AssetOptions::Flora(_) | AssetOptions::Deadwood(_) => false,
            AssetOptions::Stone(_) => cfg!(not(feature = "gpu")),
            AssetOptions::Plant(_) | AssetOptions::Mushroom(_) => true,
        }
    })
}

/// Draws the Flora, dead wood and pooled stones of `layer` straight from the
/// GPU's buffer, as children of `holder`.
fn spawn_from_buffer(commands: &mut Commands, holder: Entity, layer: &GpuLayer) {
    let Some(buffer) = layer.buffer() else {
        return;
    };
    let source = PlacedBuffer {
        device: layer.device().clone(),
        buffer: buffer.clone(),
    };
    let entries = &layer.settings().entries;

    // One batch per Flora specimen.
    for group in layer.groups() {
        if let AssetOptions::Flora(options) = entries[&group.entry].asset.options() {
            let seed = layer.specimen_seed(&group.entry);
            commands.spawn((
                FloraBatch {
                    options: options.clone(),
                    specimen: options.specimen_id(seed, group.variant),
                    copies: FloraCopies::Placed {
                        source: source.clone(),
                        copies: group.copies,
                    },
                },
                ChildOf(holder),
            ));
        }
    }

    // One pool per class of stones.
    #[cfg(feature = "gpu")]
    for (key, entry) in entries {
        let AssetOptions::Stone(stone) = entry.asset.options() else {
            continue;
        };
        let groups = layer.groups().filter(|group| group.entry == *key);
        let variants: Vec<_> = groups.map(|group| (group.variant, group.copies)).collect();
        if !variants.is_empty() {
            commands.spawn((
                stones::PooledClass {
                    pool: procgena_stone_bevy::StonePool {
                        options: stone.clone(),
                        variants: entry.placement.variants,
                        stretch_jitter: 0.,
                        world_seed: layer.specimen_seed(key),
                    },
                    source: source.clone(),
                    variants,
                },
                ChildOf(holder),
            ));
        }
    }

    // All the layer's dead wood together.
    let is_wood =
        |entry: &ChildKey| matches!(entries[entry].asset.options(), AssetOptions::Deadwood(_));
    if layer.groups().any(|group| is_wood(&group.entry)) {
        let layer = Arc::new(layer.clone());
        commands.spawn((DeadwoodPlacedParams { layer }, ChildOf(holder)));
    }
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

    spawn_from_buffer(commands, holder, layer);

    // The other kinds are drawn from the copies on the CPU.
    let Some(layer) = copies.and_then(|copies| copies.get(layer.key().as_str())) else {
        return holder;
    };
    for (key, entry) in &layer.settings.entries {
        let copies = layer.copies().iter().filter(|c| c.entry == *key);
        match entry.asset.options() {
            AssetOptions::Plant(plant) => {
                cover::draw(commands, holder, area.size, layer, key, plant);
            }
            AssetOptions::Mushroom(options) => {
                for copy in copies {
                    let mut options = options.clone();
                    options.default_seed = layer.variant_seed(key, copy.variant);
                    commands.spawn((
                        MushroomParams::new(options),
                        Transform::from_matrix(Mat4::from(copy.transform)),
                        ChildOf(holder),
                    ));
                }
            }
            #[cfg(not(feature = "gpu"))]
            AssetOptions::Stone(options) => {
                for copy in copies {
                    let seed = layer.specimen_seed(key);
                    commands.spawn((
                        StoneParams::new(options.variant(seed, copy.variant, 0.)),
                        Transform::from_matrix(Mat4::from(copy.transform)),
                        ChildOf(holder),
                    ));
                }
            }
            _ => {}
        }
    }
    holder
}
