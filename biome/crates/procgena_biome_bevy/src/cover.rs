//! Submit one descriptor per placed copy. The field shader expands crowns
//! without scattering a second set of plants over this patch.

use bevy::prelude::*;
use procgena_biome::PlacedLayer;
use procgena_core::ChildKey;
use procgena_plant_bevy::{CoverEntry, PlacedClump, PlacedClumps, PlantCover, PlantParams};

pub(super) fn draw(
    commands: &mut Commands,
    parent: Entity,
    size: Vec2,
    layer: &PlacedLayer,
    key: &ChildKey,
    plant: &PlantParams,
) {
    let placement = &layer.settings.entries[key].placement;
    // Packed stem heights are fractions of the entry's maximum height.
    let largest = placement.size[1];
    let copies: Vec<_> = layer
        .copies()
        .iter()
        .filter(|c| c.entry == *key)
        .map(|copy| {
            let basis = |axis: Vec3| {
                let v = copy.transform.transform_vector3(axis);
                Vec3::new(v.x, copy.ground_gradient.dot(v.xz()), v.z)
            };
            PlacedClump {
                root: Vec3::from(copy.transform.translation),
                x_axis: basis(Vec3::X),
                z_axis: basis(Vec3::Z),
                seed: layer.variant_seed(key, copy.variant),
                scale: copy.transform.matrix3.z_axis.length() / largest,
            }
        })
        .collect();
    if copies.is_empty() {
        return;
    }
    let clumps = PlacedClumps {
        copies: copies.into(),
        crowns: plant.crowns_per_clump,
        radius: plant.clump_radius,
        tufts: plant.tufts,
        tuft_size: plant.tuft_size,
    };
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
    commands.spawn((cover, clumps, ChildOf(parent)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec2;
    use procgena_biome::{EcotopeRecipe, PlacementArea, PlacementInput};

    #[test]
    fn placed_clumps_are_batched_by_species_and_keep_the_layer_look() {
        let area = PlacementArea::new(DVec2::new(8., -6.), Vec2::splat(8.));
        let mut library = procgena_core::library::Library::new();
        procgena_biome::register(&mut library);
        library
            .load_assets(&procgena_core::library::assets_dir())
            .expect("the assets folder reads");
        let recipe = library.resolve::<EcotopeRecipe>("mature_bracken").unwrap();
        let eco = &recipe.ecotope;
        let ramp = |point: DVec2| (0.25 * point.x - 0.1 * point.y) as f32;
        let input = PlacementInput::new(&ramp, area, 432);
        let placed = eco.place_on_gpu(&input, None).unwrap();
        let patch = placed.read().unwrap();
        let layer = patch.get("foliage").unwrap();
        let copies: Vec<_> = layer
            .copies()
            .iter()
            .filter(|c| c.entry.as_str() == "p02_mature_bracken")
            .collect();
        assert!(!copies.is_empty());
        let mut world = World::new();
        crate::spawn_ecotope(&mut world.commands(), &placed, &patch);
        world.flush();
        let mut query = world.query::<(&PlantCover, &PlacedClumps)>();
        assert_eq!(query.iter(&world).count(), 2);
        let (cover, roots) = query
            .iter(&world)
            .find(|(c, _)| c.options.plants[0].plant.stems_per_plant == 3)
            .unwrap();
        assert_eq!(cover.options.variation.patch_amount, 0.35);
        assert_eq!(roots.crowns, 3);
        assert_eq!(roots.copies.len(), copies.len());
        for (clump, copy) in roots.copies.iter().zip(copies) {
            assert_eq!(clump.root, Vec3::from(copy.transform.translation));
            assert_eq!(clump.seed, layer.variant_seed(&copy.entry, copy.variant));
            for offset in [clump.x_axis, clump.z_axis] {
                let p = clump.root + offset;
                let ground = ramp(area.centre + p.xz().as_dvec2());
                assert!((p.y - ground).abs() < 1e-5);
            }
        }
    }
}
