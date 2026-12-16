//! Expand each pooled specimen once, then give the field renderer the
//! transformed roots. Never scatter a second set of plants over this patch.
use std::f32::consts::TAU;

use bevy::prelude::*;
use procgena_biome::PlacedLayer;
use procgena_core::ChildKey;
use procgena_plant_bevy::{CoverEntry, PlacedCrown, PlacedCrowns, PlantCover, PlantParams};

pub(super) fn draw(
    commands: &mut Commands,
    parent: Entity,
    size: Vec2,
    layer: &PlacedLayer,
    key: &ChildKey,
    plant: &PlantParams,
) {
    let placement = &layer.settings.entries[key].placement;
    let variants: Vec<_> = (0..placement.variants)
        .map(|slot| {
            plant
                .crowns(layer.variant_seed(key, slot))
                .collect::<Vec<_>>()
        })
        .collect();
    // Packed stem heights are fractions of the entry's maximum height.
    let largest = placement.size[1];
    let mut roots = Vec::new();
    for copy in layer.copies().iter().filter(|c| c.entry == *key) {
        let forward = copy.transform.matrix3.z_axis;
        let yaw = forward.x.atan2(forward.z) / TAU;
        let scale = forward.length() / largest;
        for crown in &variants[copy.variant as usize] {
            let mut offset =
                copy.transform
                    .transform_vector3(Vec3::new(crown.offset.x, 0., crown.offset.y));
            offset.y = copy.ground_gradient.dot(offset.xz());
            roots.push(PlacedCrown {
                root: Vec3::from(copy.transform.translation) + offset,
                facing: crown.facing + yaw,
                seed: crown.seed,
                scale,
            });
        }
    }
    if roots.is_empty() {
        return;
    }
    let mut look = *plant;
    look.density = placement.density;
    look.height *= largest;
    look.width *= largest;
    look.head_width *= largest;
    look.accent.height *= largest;
    look.accent.width *= largest;
    look.accent.head_width *= largest;
    let mut cover = PlantCover::new(size, vec![CoverEntry::new(look)]);
    if let Some(a) = layer.settings.appearance {
        cover.options.wind_scale = a.wind_scale;
        cover.options.toon_bands = a.toon_bands;
        cover.options.variation = a.variation;
        cover.options.ground_tint = a.ground_tint;
    }
    commands.spawn((cover, PlacedCrowns(roots.into()), ChildOf(parent)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec2;
    use procgena_biome::{EcotopeRecipe, PlacementArea, PlacementInput};

    #[test]
    fn placed_clumps_are_batched_by_species_and_keep_the_layer_look() {
        let area = PlacementArea::new(DVec2::new(8., -6.), Vec2::splat(8.));
        let eco = &EcotopeRecipe::mature_bracken().ecotope;
        let ramp = |point: DVec2| (0.25 * point.x - 0.1 * point.y) as f32;
        let patch = eco.place(&PlacementInput::new(&ramp, area, 432)).unwrap();
        let layer = patch.get("foliage").unwrap();
        let copies: Vec<_> = layer
            .copies()
            .iter()
            .filter(|c| c.entry.as_str() == "p02_mature_bracken")
            .collect();
        assert!(!copies.is_empty());
        let mut world = World::new();
        crate::spawn_ecotope(&mut world.commands(), &patch, area);
        world.flush();
        let mut query = world.query::<(&PlantCover, &PlacedCrowns)>();
        assert_eq!(query.iter(&world).count(), 2);
        let (cover, roots) = query
            .iter(&world)
            .find(|(c, _)| c.options.plants[0].plant.stems_per_plant == 3)
            .unwrap();
        assert_eq!(cover.options.variation.patch_amount, 0.35);
        assert_eq!(roots.0.len(), copies.len() * 3);
        for (clump, copy) in roots.0.as_chunks::<3>().0.iter().zip(copies) {
            let centre = Vec3::from(copy.transform.translation);
            assert!(
                clump
                    .iter()
                    .all(|c| c.root.xz().distance(centre.xz()) < 0.59)
            );
            assert_ne!(clump[0].root, clump[1].root);
            for c in clump {
                let ground = ramp(area.centre + c.root.xz().as_dvec2());
                assert!((c.root.y - ground).abs() < 1e-5);
            }
        }
    }
}
