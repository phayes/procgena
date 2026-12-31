//! The built-in recipes this tool compares, and how one copy of each is
//! placed.

use std::sync::{Arc, LazyLock};

use bevy::math::{Affine3A, DVec2};
use bevy::prelude::*;
use procgena_biome::{
    Asset, AssetOptions, Ecotope, EcotopePlacement, EcotopeRecipe, PlacementArea, PlacementInput,
};
use procgena_core::library::{Library, assets_dir, link};
use procgena_core::{CopyAddress, DEFAULT_BASE_SEED, FlatGround};
use procgena_deadwood_bevy::{DeadwoodLayerParams, LayerGround, default_deadwood_impostor};
use procgena_flora_bevy::FloraBatch;
use procgena_impostor_bevy::{BakeSettings, ViewCoverage};
use procgena_mushroom_bevy::{MushroomLayerParams, default_mushroom_impostor};
use procgena_stone_bevy::{PooledStone, StonePool, default_stone_impostor};

/// One recipe to compare: its asset kind and its built-in name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    /// The asset kind, as an Ecotope file names it: `flora`, `stone`,
    /// `deadwood` or `mushroom`.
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
        ("deadwood", "fallen_limb"),
        ("mushroom", "fly_agaric"),
    ]
    .into_iter()
    .map(|(kind, name)| Subject { kind, name })
    .collect()
}

/// A library of the built-in recipes of every kind an Ecotope names, read
/// from the assets folder once.
///
/// # Panics
///
/// If the assets folder can't be read.
fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        procgena_biome::register(&mut library);
        library
            .load_assets(&assets_dir())
            .expect("readable assets folder");
        library
    });
    LIBRARY.clone()
}

impl Subject {
    /// The subject's built-in recipe as an Ecotope entry's asset.
    ///
    /// # Errors
    ///
    /// Returns a message when the recipe is unknown or its settings don't
    /// read as its kind's.
    fn asset(self) -> Result<Asset, String> {
        let failed = |e: &dyn std::fmt::Display| format!("{} {}: {e}", self.kind, self.name);
        let settings = library()
            .settings(self.kind, self.name)
            .map_err(|e| failed(&e))?;
        Asset::new(self.kind, link(self.name.into(), settings)).map_err(|e| failed(&e))
    }

    /// How the subject's impostor is baked: its view count and the
    /// directions it covers. `None` for a kind this tool can't place.
    pub fn bake_settings(self) -> Option<BakeSettings> {
        match self.kind {
            // `procgena_flora_bevy` keeps these in a private module: six
            // views of 192 pixels along each side, down to 45 degrees below
            // the horizon.
            "flora" => Some(
                BakeSettings::new(6, 192).with_coverage(ViewCoverage::from_lowest_elevation(-45.0)),
            ),
            "stone" => Some(default_stone_impostor()),
            "deadwood" => Some(default_deadwood_impostor()),
            "mushroom" => Some(default_mushroom_impostor()),
            _ => None,
        }
    }

    /// Spawns exactly one copy of the subject, at or near the World origin,
    /// and returns the entity to despawn when done with it.
    ///
    /// # Errors
    ///
    /// Returns a message when the recipe is unknown or its kind is not one
    /// this tool can place.
    pub fn spawn(self, world: &mut World) -> Result<Entity, String> {
        let asset = self.asset()?;
        match asset.options() {
            AssetOptions::Flora(options) => Ok(world
                .spawn(FloraBatch {
                    specimen: options.specimen_id(DEFAULT_BASE_SEED, 0),
                    options: options.clone(),
                    copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)].into(),
                })
                .id()),
            AssetOptions::Stone(options) => {
                let pool = world
                    .resource_mut::<Assets<StonePool>>()
                    .add(StonePool::new(options.clone(), 1));
                Ok(world.spawn(PooledStone { pool, variant: 0 }).id())
            }
            AssetOptions::Deadwood(_) => {
                let (ecotope, _) = self.one_copy_ecotope()?;
                Ok(world
                    .spawn(DeadwoodLayerParams {
                        ecotope,
                        base_seed: DEFAULT_BASE_SEED,
                        size: one_copy_area().size,
                        ground: LayerGround::Flat,
                    })
                    .id())
            }
            AssetOptions::Mushroom(_) => {
                let (ecotope, _) = self.one_copy_ecotope()?;
                Ok(world
                    .spawn(MushroomLayerParams {
                        ecotope,
                        base_seed: DEFAULT_BASE_SEED,
                        ground: Arc::new(FlatGround),
                        area: one_copy_area(),
                        mask: None,
                    })
                    .id())
            }
            AssetOptions::Plant(_) => Err(format!(
                "{} {}: plants have no impostor to compare",
                self.kind, self.name
            )),
        }
    }

    /// A one-entry Ecotope of this subject, with its seed chosen so that it
    /// places exactly one copy on flat ground over [`one_copy_area`], and
    /// that placement.
    ///
    /// Deadwood and mushrooms draw through the shared instanced renderer
    /// only when an Ecotope places them, so this is how one copy of them is
    /// drawn.
    ///
    /// # Errors
    ///
    /// Returns a message when the Ecotope cannot be read or placed, or no
    /// seed below 1000 places exactly one copy.
    fn one_copy_ecotope(self) -> Result<(Ecotope, EcotopePlacement), String> {
        let yaml = format!(
            "ecotope:\n  layers:\n    one:\n      algorithm: points\n      priority: 100\n      \
             entries:\n        subject: {{ {}: {}, density: 0.04, variants: 1 }}\n",
            self.kind, self.name
        );
        let mut ecotope = library()
            .read::<EcotopeRecipe>(self.name, &yaml)
            .map_err(|e| format!("{}: {e}", self.name))?
            .ecotope;
        for seed in 0..1000 {
            ecotope.default_seed = seed;
            let input = PlacementInput::new(&FlatGround, one_copy_area(), seed);
            let placement = ecotope
                .place(&input)
                .map_err(|e| format!("{}: {e}", self.name))?;
            let copies: usize = placement.layers().iter().map(|l| l.copies().len()).sum();
            if copies == 1 {
                return Ok((ecotope, placement));
            }
        }
        Err(format!("{}: no seed places exactly one copy", self.name))
    }
}

/// The patch of ground a one-copy Ecotope is placed over: 6 m square at the
/// World origin.
fn one_copy_area() -> PlacementArea {
    PlacementArea::new(DVec2::ZERO, Vec2::splat(6.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{MIN_BAKED_CLEARANCE, VIEWS, baked_clearance};

    #[test]
    fn views_stay_clear_of_baked_views() {
        for subject in subjects() {
            let settings = subject
                .bake_settings()
                .expect("every subject has an impostor");

            // Flora and stones stand upright; the others are turned by
            // their one-copy placement.
            let linear = if matches!(subject.kind, "deadwood" | "mushroom") {
                let (_, placement) = subject.one_copy_ecotope().unwrap();
                placement.layers()[0].copies()[0].transform.matrix3
            } else {
                bevy::math::Mat3A::IDENTITY
            };
            let to_copy = linear.inverse();

            for (i, view) in VIEWS.iter().enumerate() {
                let direction = Vec3::from(to_copy * Vec3A::from(view.direction()));
                let clearance = baked_clearance(direction, &settings);
                assert!(
                    clearance >= MIN_BAKED_CLEARANCE,
                    "{} view {i}: {clearance:.2} degrees from a baked view",
                    subject.name
                );
            }
        }
    }

    #[test]
    fn every_subject_is_a_known_recipe() {
        for subject in subjects() {
            subject.asset().unwrap();
        }
    }

    #[test]
    fn placed_subjects_get_a_one_copy_ecotope() {
        for subject in subjects() {
            if !matches!(subject.kind, "deadwood" | "mushroom") {
                continue;
            }
            let (ecotope, placement) = subject.one_copy_ecotope().unwrap();
            let again = ecotope
                .place(&PlacementInput::new(
                    &FlatGround,
                    one_copy_area(),
                    ecotope.default_seed,
                ))
                .unwrap();
            for placed in [&placement, &again] {
                let copies: usize = placed.layers().iter().map(|l| l.copies().len()).sum();
                assert_eq!(copies, 1, "{}", subject.name);
            }
        }
    }
}
