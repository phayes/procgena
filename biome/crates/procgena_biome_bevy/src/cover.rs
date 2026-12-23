//! Hands the plant renderer the placed copies of an entry. The field shader
//! expands crowns without scattering a second set of plants over this patch.

use bevy::prelude::*;
use procgena_biome::GpuLayer;
use procgena_core::ChildKey;
use procgena_core_bevy::instanced::PlacedBuffer;
use procgena_plant_bevy::{
    ClumpCopies, ClumpGroup, CoverEntry, PlacedClumpBuffer, PlacedClumps, PlantCover, PlantParams,
};

/// Draws the copies of the entry `key`, a `plant`, straight from `source`, the
/// buffer of `layer`, which was placed over an area of `size`.
pub(super) fn draw(
    commands: &mut Commands,
    parent: Entity,
    size: Vec2,
    (layer, source): (&GpuLayer, &PlacedBuffer),
    key: &ChildKey,
    plant: &PlantParams,
) {
    let groups = layer.groups().filter(|group| group.entry == *key);
    let groups: Vec<_> = groups
        .map(|group| ClumpGroup {
            copies: group.copies,
            seed: layer.variant_seed(key, group.variant),
        })
        .collect();
    if groups.is_empty() {
        return;
    }
    let settings = layer.settings();
    let placement = &settings.entries[key].placement;
    // Packed stem heights are fractions of the entry's maximum height.
    let largest = placement.size[1];
    let clumps = PlacedClumps {
        copies: ClumpCopies::Placed(PlacedClumpBuffer {
            source: source.clone(),
            groups: groups.into(),
            largest,
            // A cell belongs to the area that holds its corner, and its copy
            // can stand anywhere in it.
            overhang: settings.cell,
        }),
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
    if let Some(a) = settings.appearance {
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
        crate::spawn_ecotope(&mut world.commands(), &placed, None);
        world.flush();
        let mut query = world.query::<(&PlantCover, &PlacedClumps)>();
        assert_eq!(query.iter(&world).count(), 2);
        let (cover, roots) = query
            .iter(&world)
            .find(|(c, _)| c.options.plants[0].plant.stems_per_plant == 3)
            .unwrap();
        assert_eq!(cover.options.variation.patch_amount, 0.35);
        assert_eq!(roots.crowns, 3);

        // Every copy is drawn from the layer's own buffer, from the seed of
        // its variant.
        let ClumpCopies::Placed(drawn) = &roots.copies else {
            panic!("the copies are listed on the CPU");
        };
        let foliage = placed.layers().iter().find(|l| l.key() == layer.key());
        assert!(drawn.source.compute.is_same(placed.compute()));
        assert_eq!(Some(&drawn.source.buffer), foliage.unwrap().buffer());
        let entry = &copies[0].entry;
        let mut variants: Vec<_> = copies.iter().map(|copy| copy.variant).collect();
        variants.sort_unstable();
        variants.dedup();
        assert_eq!(drawn.groups.len(), variants.len());
        for (group, variant) in drawn.groups.iter().zip(variants) {
            let own = copies.iter().filter(|copy| copy.variant == variant);
            assert_eq!(group.copies.len(), own.count());
            assert_eq!(group.seed, layer.variant_seed(entry, variant));
        }

        // Each cover draws the ranges of its own species, and together they
        // draw every copy.
        let mut drawn_copies = 0;
        for (cover, clumps) in query.iter(&world) {
            let ClumpCopies::Placed(drawn) = &clumps.copies else {
                panic!("the copies are listed on the CPU");
            };
            let bracken = cover.options.plants[0].plant.stems_per_plant == 3;
            let own = foliage.unwrap().groups();
            let own = own.filter(|group| (group.entry == *entry) == bracken);
            let own: Vec<_> = own
                .map(|group| ClumpGroup {
                    seed: layer.variant_seed(&group.entry, group.variant),
                    copies: group.copies,
                })
                .collect();
            assert_eq!(*drawn.groups, *own);
            drawn_copies += own.iter().map(|group| group.copies.len()).sum::<usize>();
        }
        assert_eq!(drawn_copies, layer.copies().len());

        // No copy is larger, or stands further out, than the renderer expects.
        for copy in copies {
            let scale = copy.transform.matrix3.z_axis.length();
            assert!(scale <= drawn.largest * 1.0001);
            let out = copy.transform.translation.xz().abs() - area.size * 0.5;
            assert!(out.max_element() <= drawn.overhang);
        }
    }
}
