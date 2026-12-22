//! Draw an Ecotope's authoritative instances. Each layer has one parent at the patch centre.
use std::sync::Arc;

use bevy::prelude::*;
use procgena_biome::{AssetOptions, EcotopePlacement, GpuLayer, GpuPlacement};
use procgena_core_bevy::instanced::PlacedBuffer;
use procgena_deadwood_bevy::DeadwoodPlacedParams;
use procgena_flora_bevy::{FloraBatch, FloraCopies};
use procgena_mushroom_bevy::MushroomPlacedParams;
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
/// Draws an Ecotope that is already placed.
///
/// `copies` are those that `placed` gives when [read](GpuPlacement::read).
/// They are only needed for stones, and only without the `gpu` feature: stones
/// aren't drawn then if `copies` is `None`.
///
/// Before placing the Ecotope, pass the app's current
/// [`RenderCompute`](procgena_core_bevy::RenderCompute) to
/// [`procgena_biome::set_placement_device`]. If the renderer changes, set
/// the new context and place the Ecotope again. The renderer skips buffers
/// from other contexts and logs a warning.
pub fn spawn_ecotope(
    commands: &mut Commands,
    placed: &GpuPlacement,
    copies: Option<&EcotopePlacement>,
) -> Entity {
    let root = commands.spawn(EcotopeRoot).id();
    for layer in placed.layers() {
        spawn_layer(commands, root, placed, layer, copies);
    }
    root
}

/// Whether drawing `layer` needs its copies on the CPU: it has stones, which
/// are only drawn from the GPU's buffer with the `gpu` feature.
fn needs_copies(layer: &GpuLayer) -> bool {
    let groups = &mut layer.groups();
    let entries = &layer.settings().entries;
    cfg!(not(feature = "gpu"))
        && groups.any(|group| {
            let options = entries[&group.entry].asset.options();
            matches!(options, AssetOptions::Stone(_))
        })
}

/// Draws everything of `layer` that can be drawn straight from the GPU's
/// buffer, as children of `holder`. The layer was placed over an area of
/// `size`.
fn spawn_from_buffer(commands: &mut Commands, holder: Entity, size: Vec2, layer: &GpuLayer) {
    let Some(buffer) = layer.buffer() else {
        return;
    };
    let source = PlacedBuffer {
        compute: layer.compute().clone(),
        buffer: buffer.clone(),
    };
    let entries = &layer.settings().entries;

    // One cover per kind of plant.
    for (key, entry) in entries {
        if let AssetOptions::Plant(plant) = entry.asset.options() {
            cover::draw(commands, holder, size, (layer, &source), key, plant);
        }
    }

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

    // All the layer's dead wood together, and all its mushrooms.
    let kept = Arc::new(layer.clone());
    let has = |kind: fn(&AssetOptions) -> bool| {
        let groups = &mut layer.groups();
        groups.any(|group| kind(entries[&group.entry].asset.options()))
    };
    if has(|options| matches!(options, AssetOptions::Deadwood(_))) {
        let layer = kept.clone();
        commands.spawn((DeadwoodPlacedParams { layer }, ChildOf(holder)));
    }
    if has(|options| matches!(options, AssetOptions::Mushroom(_))) {
        commands.spawn((MushroomPlacedParams { layer: kept }, ChildOf(holder)));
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

    spawn_from_buffer(commands, holder, area.size, layer);

    // Without stone pools, each stone is an entity of its own.
    #[cfg(not(feature = "gpu"))]
    if let Some(layer) = copies.and_then(|copies| copies.get(layer.key().as_str())) {
        for copy in layer.copies() {
            let AssetOptions::Stone(options) = layer.settings.entries[&copy.entry].asset.options()
            else {
                continue;
            };
            let seed = layer.specimen_seed(&copy.entry);
            commands.spawn((
                StoneParams::new(options.variant(seed, copy.variant, 0.)),
                Transform::from_matrix(Mat4::from(copy.transform)),
                ChildOf(holder),
            ));
        }
    }
    #[cfg(feature = "gpu")]
    let _ = copies;
    holder
}
