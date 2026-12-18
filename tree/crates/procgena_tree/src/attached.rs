//! The fruit and flower clusters a tree grows: which cluster, where on the
//! branches, and how many different clusters it draws from.

use procgena_core::library::{ReferenceSlot, link, read_link, slot_reference};
use procgena_core::recipe::{Recipe, from_value, merge, to_value};
use procgena_fruit::FruitOptions;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::options::{Checker, OptionsError};

/// The number of distinct clusters a tree's fruit or flowers draw from
/// unless set otherwise; see [`AttachedFruit::default_slots`].
pub const DEFAULT_FRUIT_SLOTS: u32 = 6;

/// Fruit or flower clusters grown on a tree: what each cluster is, and
/// where the tree grows them.
///
/// The clusters themselves are `procgena_fruit` specimens. A tree grows a
/// few distinct ones, its *slots*, and each cluster on its branches shows
/// one of them, turned and scaled into place. Every tree grown from the same
/// settings and seed shows the same clusters in the same places.
///
/// In a `.tree.yml` file, [`fruit`](Self::fruit) is a recipe key, a map of
/// cluster settings that names a recipe as its `base` and gives only what
/// differs, or a map of cluster settings laid over the defaults. Under the
/// tree's [`fruit`](crate::TreeOptions::fruit) it names a `procgena_fruit`
/// fruit recipe (`fruit: apple`); under its
/// [`flowers`](crate::TreeOptions::flowers) it names a flower recipe
/// (`fruit: dogwood_bloom`). A file that names a recipe must be read
/// through a recipe library (`procgena_core::library::Library::read`),
/// which looks the recipe up; read without one, it is refused. When
/// deserialized, omitted fields use their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttachedFruit {
    /// What each cluster is: its arrangement, its items' shape, colour and
    /// maturity, and how much its items vary.
    pub fruit: FruitSource,
    /// Where on the branches clusters grow, and how each is turned and
    /// scaled there.
    pub placement: ClusterPlacement,
    /// How many distinct clusters the tree draws from when built on its own;
    /// at least 1 and at most 256. More gives more variety at the cost of
    /// more meshes. A World may set its own number. It is not part of the
    /// tree's options hash, but it is part of its
    /// [`TreeCacheKey`](crate::TreeCacheKey).
    pub default_slots: u32,
}

/// Where a tree grows fruit or flower clusters, and how it turns and scales
/// each one.
///
/// Set [`count`](Self::count), [`density`](Self::density) or
/// [`tips`](Self::tips) above zero for clusters to grow. When deserialized,
/// omitted fields use their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClusterPlacement {
    /// First branch level allowed to carry clusters: 0 includes the trunk,
    /// 1 starts with branches growing from it, and so on. Deeper levels are
    /// also included. A value beyond the tree's branch levels grows no clusters.
    pub min_level: u32,
    /// Chance of an extra cluster at each eligible branch tip, from 0 (never)
    /// to 1 (always). The branch must meet [`min_level`](Self::min_level) and
    /// have no continuation at its tip: only the deepest level on deciduous
    /// trees, or any level on evergreen trees.
    pub tips: f32,
    /// Clusters along each eligible branch, in addition to any tip cluster.
    pub count: u32,
    /// Extra side clusters per metre of branch length, added to
    /// [`count`](Self::count). Only the part of the branch after
    /// [`start`](Self::start) is measured, so long branches get more clusters
    /// than short ones. Fractional results are rounded up or down at random.
    /// Must be finite and non-negative.
    pub density: f32,
    /// Start of the region used for side clusters, from 0 (branch base) to
    /// 1 (branch tip). Does not affect the chance of a tip cluster.
    pub start: f32,
    /// Maximum random tilt of each cluster away from the direction its
    /// cluster settings face ([`procgena_fruit::Facing`]), in degrees. Must
    /// be finite and non-negative; zero keeps that direction exactly.
    pub facing_jitter: f32,
    /// Size of each cluster relative to its cluster settings: 1 keeps it, 0.5
    /// halves it, stalks included. Must be finite and above zero.
    pub scale: f32,
    /// Random variation of [`scale`](Self::scale), from 0 (none) to 1. For
    /// example, 0.2 scales each cluster by 80% to 120% of `scale`.
    pub scale_variance: f32,
}

impl Default for AttachedFruit {
    /// The default cluster settings, two side clusters per branch from
    /// level 1, and [`DEFAULT_FRUIT_SLOTS`] slots.
    fn default() -> Self {
        Self {
            fruit: FruitSource::default(),
            placement: ClusterPlacement::default(),
            default_slots: DEFAULT_FRUIT_SLOTS,
        }
    }
}

impl Default for ClusterPlacement {
    /// Two side clusters per branch from level 1, over the outer 70% of the
    /// branch, tilted up to 15°, at their own size.
    fn default() -> Self {
        Self {
            min_level: 1,
            tips: 0.0,
            count: 2,
            density: 0.0,
            start: 0.3,
            facing_jitter: 15.0,
            scale: 1.0,
            scale_variance: 0.0,
        }
    }
}

impl AttachedFruit {
    /// Clusters from recipe settings `fruit`, placed with `placement`, with
    /// [`DEFAULT_FRUIT_SLOTS`] slots.
    pub fn new(fruit: FruitOptions, placement: ClusterPlacement) -> Self {
        Self {
            fruit: fruit.into(),
            placement,
            default_slots: DEFAULT_FRUIT_SLOTS,
        }
    }

    /// Whether any cluster can grow: some count, density or tip chance.
    pub fn grows(&self) -> bool {
        let p = &self.placement;
        p.count > 0 || p.density > 0.0 || p.tips > 0.0
    }

    /// Checks the placement, the slot count and the cluster settings,
    /// naming failing settings under `v`'s group.
    pub(crate) fn validate(&self, v: &Checker) -> Result<(), OptionsError> {
        let p = &self.placement;
        v.unit(p.tips, "placement.tips")?;
        v.non_negative(p.density, "placement.density")?;
        v.unit(p.start, "placement.start")?;
        v.non_negative(p.facing_jitter, "placement.facing_jitter")?;
        v.check(
            p.scale > 0.0 && p.scale.is_finite(),
            "placement.scale",
            "a finite value above 0",
        )?;
        v.unit(p.scale_variance, "placement.scale_variance")?;
        v.check(
            (1..=procgena_core::MAX_SLOTS).contains(&self.default_slots),
            "default_slots",
            "between 1 and 256",
        )?;
        self.fruit.validate().map_err(|error| match error {
            procgena_fruit::OptionsError::InvalidSetting { field, requirement } => {
                OptionsError::InvalidSetting {
                    field: format!("{}.fruit.{field}", v.0),
                    requirement,
                }
            }
            _ => OptionsError::InvalidSetting {
                field: format!("{}.fruit", v.0),
                requirement: "valid fruit settings",
            },
        })
    }
}

/// The cluster settings of [`AttachedFruit::fruit`], with the fruit or
/// flower recipe they were read from, if any.
///
/// It reads as its [`FruitOptions`] wherever those are expected. A tree
/// file read through a library (see [`AttachedFruit`]) keeps the recipe its
/// author named, and writes it back when saved. Changing the settings
/// through [`settings_mut`](Self::settings_mut) forgets the recipe, so the
/// changed settings are written in full.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FruitSource {
    /// The reference as its author wrote it: a recipe key, or a map of
    /// settings with a `base`. `None` for settings given in full.
    reference: Option<Value>,
    /// The full cluster settings.
    settings: FruitOptions,
}

impl FruitSource {
    /// Cluster settings given in full, read from no recipe.
    pub fn new(settings: FruitOptions) -> Self {
        Self {
            reference: None,
            settings,
        }
    }

    /// The full cluster settings.
    pub fn settings(&self) -> &FruitOptions {
        &self.settings
    }

    /// The cluster settings, to change them. The recipe they were read from
    /// is forgotten, so they are saved in full.
    pub fn settings_mut(&mut self) -> &mut FruitOptions {
        self.reference = None;
        &mut self.settings
    }

    /// What the tree file named, as its author wrote it: a fruit or flower
    /// recipe key, or a map of settings with a `base`. `None` for settings
    /// given in full.
    pub fn reference(&self) -> Option<&Value> {
        self.reference.as_ref()
    }
}

impl From<FruitOptions> for FruitSource {
    fn from(settings: FruitOptions) -> Self {
        Self::new(settings)
    }
}

impl std::ops::Deref for FruitSource {
    type Target = FruitOptions;

    fn deref(&self) -> &FruitOptions {
        &self.settings
    }
}

impl PartialEq<FruitOptions> for FruitSource {
    fn eq(&self, other: &FruitOptions) -> bool {
        self.settings == *other
    }
}

impl Serialize for FruitSource {
    /// Writes a link to the recipe the settings were read from, or the
    /// settings in full when there is none.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.reference {
            Some(reference) => {
                link(reference.clone(), to_value(&self.settings)).serialize(serializer)
            }
            None => self.settings.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for FruitSource {
    /// Reads a link a library made, or a map of settings laid over the
    /// defaults. A recipe key, or a map with a `base`, is refused: only a
    /// library can look it up.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;

        // A link: the reference and the settings it names.
        let value = Value::deserialize(deserializer)?;
        let settings = |value: Value| from_value::<FruitOptions>(value, "fruit");
        if let Some((reference, resolved)) = read_link(&value).map_err(D::Error::custom)? {
            return Ok(Self {
                reference: Some(reference.clone()),
                settings: settings(resolved.clone()).map_err(D::Error::custom)?,
            });
        }

        // A reference that no library has linked.
        if let Some(key) = slot_reference(&value) {
            return Err(D::Error::custom(format!(
                "the fruit or flower recipe {key:?} can't be looked up without a library: \
                 open the file through a library (Library::read or Library::resolve)"
            )));
        }

        // Settings laid over the defaults.
        match value {
            Value::Object(changes) => {
                let mut value = to_value(&FruitOptions::default());
                merge(&mut value, Value::Object(changes));
                settings(value).map(Self::new).map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom(
                "fruit must be a recipe key or a map of settings",
            )),
        }
    }
}

/// The fruit and flower recipes a tree's settings name: `fruit.fruit` names
/// a fruit recipe and `flowers.fruit` a flower recipe.
pub(crate) fn fruit_slots(settings: &Value) -> Vec<ReferenceSlot> {
    [
        ("fruit", procgena_fruit::FruitRecipe::KIND),
        ("flowers", procgena_fruit::FlowerRecipe::KIND),
    ]
    .into_iter()
    .filter_map(|(part, kind)| {
        let slot = settings.get(part)?.get("fruit")?;
        Some(ReferenceSlot {
            path: format!("{part}.fruit"),
            kind,
            reference: slot_reference(slot)?.to_owned(),
        })
    })
    .collect()
}
