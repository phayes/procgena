//! Hanging and climbing plants, which grow over the surface of another object:
//! ivy on a wall, pothos that trails from a shelf, or petunias on a balcony.
//!
//! A vine can't be built without a host, so its settings say only what grows and
//! how. Where it grows is given when it is built, or found on the host when
//! [`VineStart`] asks for that. The plants, their settings and the growth follow
//! ProcThreeTree 2.31.0; see [`NOTICE`](crate::NOTICE).

mod plants;

pub use plants::{FlowerForm, VineFlower, VineHabit, VinePlant, VineTraits};

use std::borrow::Cow;
use std::ops::RangeInclusive;

use procgena_core::{ContentHash, ContentHasher, GeneratorKind, OptionsHash, PoolId, SpecimenId};
use serde::{Deserialize, Serialize};

use crate::GameLevel;

/// The generator kind of every vine: the first half of its [`PoolId`].
///
/// Its key, `"vine.generator.kind"`, is frozen: changing it would give every
/// vine a new shape inside a World.
pub const VINE_KIND: GeneratorKind = GeneratorKind::from_key("vine.generator.kind");

/// The text of `vine.meta.yml`: each vine setting's label, description, range
/// and conditions, for tools that edit vine recipes. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const VINE_META: &str = include_str!("vine.meta.yml");

/// The most different plants that can share one vine.
pub const MAX_VINE_PLANTS: usize = 6;

/// A named, ready-made hanging or climbing plant.
///
/// A vine recipe is a `.vine.yml` file. The built-in ones are files in
/// procgena's assets folder (`assets/recipes/vine/`): read them through a
/// `procgena_core::library::Library`, which also finds the `base` a file of
/// your own names.
#[derive(Clone, Debug, PartialEq)]
pub struct VineRecipe {
    /// The recipe's key, such as `"english_ivy"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"English Ivy"`.
    pub name: Cow<'static, str>,
    /// What the plant looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under.
    pub group: Cow<'static, str>,
    /// The settings. They are always valid for a recipe read from a file.
    pub vine: VineOptions,
}

procgena_core::recipe_type! {
    VineRecipe {
        vine: VineOptions,
        check: |options| options.validate(),
    }
}

/// Settings for one planting of up to [`MAX_VINE_PLANTS`] hanging and climbing
/// plants.
///
/// Lengths are in metres, and factors multiply what is usual for each plant.
/// The default names no plant yet: set at least one share of [`mix`](Self::mix).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VineOptions {
    /// Decides the shape of a vine that is built on its own.
    pub default_seed: u32,
    /// Whether the plants hang, climb or do both.
    pub style: VineStyle,
    /// Which plants grow, and how much of each.
    pub mix: VineMix,
    /// Colours of the flowers.
    pub flower_colors: VineFlowerColors,
    /// Where the vine starts when it isn't told where to grow.
    pub start: VineStart,
    /// Length of the longest strands, from 0.1 to 12 m.
    pub length: f32,
    /// How densely the plants cover their host, from 0.25 to 2.
    pub thickness: f32,
    /// Size of the leaves as a factor, from 0.5 to 2.
    pub leaf_size: f32,
    /// Number of flowers as a factor, from 0 (none) to 2. Only some plants
    /// flower.
    pub flowers: f32,
    /// How much the strands of a curtain differ in length, from 0 to 1.
    pub uneven: f32,
    /// How high a vine climbs from its root, from 0.5 to 15 m.
    pub climb_height: f32,
    /// How far a vine spreads to each side of its root, from 0.3 to 6 m.
    pub climb_width: f32,
    /// The detail that the vine is drawn at up close.
    ///
    /// It is not part of the vine's name ([`pool_id`](Self::pool_id)): changing
    /// it changes how finely the vine is built, not how it grows.
    pub game_level: GameLevel,
}

/// How plants grow on their host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VineStyle {
    /// Each plant grows as it does in nature; see [`VineTraits::habit`].
    #[default]
    Automatic,
    /// Every plant hangs down in strands.
    Hang,
    /// Every plant creeps over the surface.
    Climb,
    /// Every plant creeps over the surface, and hangs down where that ends.
    Both,
}

/// Where a vine starts by itself when no roots and no area are given for it.
/// With both off, such a vine can't grow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VineStart {
    /// Vines climb from the foot of the host, all around it. The distance
    /// between them follows [`VineOptions::climb_width`].
    pub foot: bool,
    /// Plants grow along the upper edges of the host, such as the rim of a
    /// planter, the front of a ledge or the top of a wall.
    pub edges: bool,
}

/// How much of each plant grows: 0 for none, or a share from 0.05 to 1. Only
/// the proportions between the shares count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[allow(missing_docs, reason = "each field is a plant's own name")]
pub struct VineMix {
    pub english_ivy: f32,
    pub variegated_ivy: f32,
    pub boston_ivy: f32,
    pub virginia_creeper: f32,
    pub creeping_jenny: f32,
    pub golden_pothos: f32,
    pub star_jasmine: f32,
    pub bougainvillea: f32,
    pub trailing_petunia: f32,
    pub ivy_geranium: f32,
}

/// Flower colours, as sRGB values written as `0xRRGGBB`. The other plants have
/// no flowers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[allow(missing_docs, reason = "each field is a plant's own name")]
pub struct VineFlowerColors {
    pub creeping_jenny: u32,
    pub star_jasmine: u32,
    pub bougainvillea: u32,
    pub trailing_petunia: u32,
    pub ivy_geranium: u32,
}

impl Default for VineFlowerColors {
    /// The usual colour of each plant.
    fn default() -> Self {
        Self {
            creeping_jenny: 0xf3d32c,
            star_jasmine: 0xfbf8ec,
            bougainvillea: 0xd6178c,
            trailing_petunia: 0xcf1f86,
            ivy_geranium: 0xee6f96,
        }
    }
}

impl Default for VineOptions {
    /// Usual settings, without a plant.
    fn default() -> Self {
        Self {
            default_seed: 1,
            style: VineStyle::Automatic,
            mix: VineMix::default(),
            flower_colors: VineFlowerColors::default(),
            start: VineStart::default(),
            length: 1.2,
            thickness: 1.0,
            leaf_size: 1.0,
            flowers: 1.0,
            uneven: 0.6,
            climb_height: 3.0,
            climb_width: 1.2,
            game_level: GameLevel::Full,
        }
    }
}

impl VineMix {
    /// The share of `plant`, or 0 when it doesn't grow.
    #[must_use]
    pub fn share(&self, plant: VinePlant) -> f32 {
        match plant {
            VinePlant::EnglishIvy => self.english_ivy,
            VinePlant::VariegatedIvy => self.variegated_ivy,
            VinePlant::BostonIvy => self.boston_ivy,
            VinePlant::VirginiaCreeper => self.virginia_creeper,
            VinePlant::CreepingJenny => self.creeping_jenny,
            VinePlant::GoldenPothos => self.golden_pothos,
            VinePlant::StarJasmine => self.star_jasmine,
            VinePlant::Bougainvillea => self.bougainvillea,
            VinePlant::TrailingPetunia => self.trailing_petunia,
            VinePlant::IvyGeranium => self.ivy_geranium,
        }
    }

    /// A mix with the share that `share` returns for each plant.
    #[must_use]
    pub fn from_shares(share: impl Fn(VinePlant) -> f32) -> Self {
        Self {
            english_ivy: share(VinePlant::EnglishIvy),
            variegated_ivy: share(VinePlant::VariegatedIvy),
            boston_ivy: share(VinePlant::BostonIvy),
            virginia_creeper: share(VinePlant::VirginiaCreeper),
            creeping_jenny: share(VinePlant::CreepingJenny),
            golden_pothos: share(VinePlant::GoldenPothos),
            star_jasmine: share(VinePlant::StarJasmine),
            bougainvillea: share(VinePlant::Bougainvillea),
            trailing_petunia: share(VinePlant::TrailingPetunia),
            ivy_geranium: share(VinePlant::IvyGeranium),
        }
    }

    /// The plants that grow, with their shares.
    pub fn plants(&self) -> impl Iterator<Item = (VinePlant, f32)> + '_ {
        VinePlant::ALL
            .into_iter()
            .map(|plant| (plant, self.share(plant)))
            .filter(|(_, share)| *share > 0.0)
    }
}

impl VineFlowerColors {
    /// The colour of `plant`'s flowers, or `None` for a plant without flowers.
    #[must_use]
    pub fn of(&self, plant: VinePlant) -> Option<u32> {
        match plant {
            VinePlant::CreepingJenny => Some(self.creeping_jenny),
            VinePlant::StarJasmine => Some(self.star_jasmine),
            VinePlant::Bougainvillea => Some(self.bougainvillea),
            VinePlant::TrailingPetunia => Some(self.trailing_petunia),
            VinePlant::IvyGeranium => Some(self.ivy_geranium),
            _ => None,
        }
    }
}

impl VineOptions {
    /// Checks that a plant grows and that every setting is in its range.
    ///
    /// # Errors
    ///
    /// Names the first setting that is wrong, and what it must be.
    pub fn validate(&self) -> Result<(), String> {
        fn check(name: &str, value: f32, range: RangeInclusive<f32>) -> Result<(), String> {
            if range.contains(&value) {
                return Ok(());
            }
            let (low, high) = range.into_inner();
            Err(format!("vine.{name} must be between {low} and {high}"))
        }
        check("length", self.length, 0.1..=12.0)?;
        check("thickness", self.thickness, 0.25..=2.0)?;
        check("leaf_size", self.leaf_size, 0.5..=2.0)?;
        check("flowers", self.flowers, 0.0..=2.0)?;
        check("uneven", self.uneven, 0.0..=1.0)?;
        check("climb_height", self.climb_height, 0.5..=15.0)?;
        check("climb_width", self.climb_width, 0.3..=6.0)?;

        // The plants.
        for plant in VinePlant::ALL {
            let share = self.mix.share(plant);
            if share != 0.0 && !(0.05..=1.0).contains(&share) {
                let key = plant.key();
                return Err(format!("vine.mix.{key} must be 0, or between 0.05 and 1"));
            }
            if self.flower_colors.of(plant).is_some_and(|c| c > 0xff_ffff) {
                let key = plant.key();
                return Err(format!(
                    "vine.flower_colors.{key} must be a colour such as 0xd6178c"
                ));
            }
        }
        match self.mix.plants().count() {
            0 => Err("vine.mix needs at least one plant with a share above 0".into()),
            count if count > MAX_VINE_PLANTS => Err(format!(
                "vine.mix has {count} plants, and at most {MAX_VINE_PLANTS} can grow together"
            )),
            _ => Ok(()),
        }
    }

    /// How `plant` grows with these settings.
    #[must_use]
    pub fn habit(&self, plant: VinePlant) -> VineHabit {
        match self.style {
            VineStyle::Automatic => plant.traits().habit,
            VineStyle::Hang => VineHabit::Hang,
            VineStyle::Climb => VineHabit::Climb,
            VineStyle::Both => VineHabit::Both,
        }
    }

    /// The detail to draw: [`game_level`](Self::game_level), or the level
    /// below it when `lower` is set.
    #[must_use]
    pub fn level(&self, lower: bool) -> GameLevel {
        self.game_level.lowered(lower)
    }

    /// The content hash of these settings, leaving out
    /// [`default_seed`](Self::default_seed) and
    /// [`game_level`](Self::game_level). It is the same on every run and
    /// platform.
    #[must_use]
    pub fn options_hash(&self) -> OptionsHash {
        OptionsHash::of(self)
    }

    /// The pool of these settings: every vine grown from them, whatever its
    /// seed and its host.
    #[must_use]
    pub fn pool_id(&self) -> PoolId {
        PoolId::new(VINE_KIND, self.options_hash())
    }

    /// Specimen `slot` of this pool in a World with seed `world_seed`. Set
    /// [`default_seed`](Self::default_seed) to the id's
    /// [`seed`](SpecimenId::seed) to build it.
    #[must_use]
    pub fn specimen_id(&self, world_seed: u32, slot: u32) -> SpecimenId {
        SpecimenId::new(world_seed, self.pool_id(), slot)
    }
}

// Lists every field without `..`, so a new setting fails to compile until it is
// hashed.
impl ContentHash for VineOptions {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self {
            default_seed: _,
            style,
            mix,
            flower_colors,
            start: VineStart { foot, edges },
            length,
            thickness,
            leaf_size,
            flowers,
            uneven,
            climb_height,
            climb_width,
            game_level: _,
        } = self;
        hasher.write_u32(match style {
            VineStyle::Automatic => 0,
            VineStyle::Hang => 1,
            VineStyle::Climb => 2,
            VineStyle::Both => 3,
        });
        for plant in VinePlant::ALL {
            hasher.write_f32(mix.share(plant));
            hasher.write_u32(flower_colors.of(plant).unwrap_or(0));
        }
        hasher.write_u32(u32::from(*foot) + 2 * u32::from(*edges));
        for value in [
            length,
            thickness,
            leaf_size,
            flowers,
            uneven,
            climb_height,
            climb_width,
        ] {
            hasher.write_f32(*value);
        }
    }
}
