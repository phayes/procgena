//! What a plant looks like on one day of the year: when it comes into leaf, flowers, sets
//! seed, turns and dies back. Adapted from ProcThreeTree's phenology.js, see
//! flora/LICENSE-TreeGen.
use crate::{FloraOptions, Recipe};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};

/// Written by `flora/tools/calendar.mjs`.
static CALENDAR: LazyLock<HashMap<String, Row>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/calendar.json")).expect("embedded calendar")
});

static ORGANS: LazyLock<HashMap<String, Organs>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/organs.json")).expect("embedded organs")
});

/// The flowers and fruit that a tree shows on some days of its year, where its profile has
/// none for them.
///
/// Heads are written like `bloom` in a profile, and clusters and fruit like `fruit`. Those
/// without a colour take the one of the [`Season`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Organs {
    /// Whole heads of flowers.
    pub heads: Option<Value>,
    /// Small flowers without petals, such as catkins.
    pub clusters: Option<Value>,
    pub fruit: Option<Value>,
    /// Fruit that stands in whole heads, as the flowers before it did.
    pub fruit_heads: Option<Value>,
    /// The `flower` and `fruit` of a shrub, written like `style` in its profile.
    pub shrub: Option<Value>,
}

/// The flowers and fruit that a plant of this species shows on its days, or `None` if its
/// profile holds them all. Pass the exact species name.
#[must_use]
pub fn seasonal_organs(species: &str) -> Option<&'static Organs> {
    ORGANS.get(species)
}

/// Whether `day`, `cutback` and `siteDay` change plants of this species. Pass the exact
/// species name, such as `English Oak`. Other species look the same all year.
#[must_use]
pub fn has_calendar(species: &str) -> bool {
    CALENDAR.contains_key(species)
}

/// Exact names of the species that change through the year, in alphabetical order.
pub fn calendar_species() -> impl Iterator<Item = &'static str> {
    let mut names: Vec<_> = CALENDAR.keys().map(String::as_str).collect();
    names.sort_unstable();
    names.into_iter()
}

/// Whether `cutback` and `siteDay` also change plants of this species: those whose dead stems
/// stand through the winter.
#[must_use]
pub fn has_dead_stems(species: &str) -> bool {
    (CALENDAR.get(species)).is_some_and(|c| c.planted.is_none() && c.winter == Winter::Standing)
}

/// How far a plant is in its year. Amounts go from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Season {
    /// Day of the year, from 1 to 365.
    pub day: i32,
    pub stage: Stage,
    /// How much of its leaves the plant has.
    pub leaves: f64,
    /// Whether the plant is dormant or has died back. Old stems may still stand.
    pub resting: bool,
    pub winter: Winter,
    /// Colour of open flowers, as a hex code. Empty for plants without flowers.
    pub flower_colour: String,
    /// Colour of ripe fruit on trees and shrubs that have any, on this day.
    pub fruit_colour: Option<String>,
    /// Colour of dead stems and leaves.
    pub dry_colour: String,
    /// How a plant of open ground grows, for those that need it.
    pub habit: Option<Habit>,
    /// Whether this is a plant of the woodland floor.
    pub woodland: bool,
    /// Whether this fern grows new fronds each year.
    pub fern: bool,
    /// Whether only the leaves at the base are out.
    pub rosette: bool,
    /// Whether only the creeping stems without flowers are left.
    pub runners_only: bool,
    /// Whether a tussock keeps only a few of its flower stems.
    pub spent_stems: bool,
    /// How much short stubble of last year's stems is left.
    pub stubble: f64,
    /// How much of last year's dead leaves still stands.
    pub thatch: f64,
    /// How far the outer blades of a grass have fallen over.
    pub lodging: f64,
    /// How bright the first leaves of spring are.
    pub flush: f64,
    /// Every how many leaves a grass has a flower stem, for grasses in which that varies.
    pub panicle_step: Option<u32>,
    /// Whether this tree or shrub flowers and fruits at the ends of its twigs, and does so on
    /// its own dates.
    pub clusters: bool,
    /// For a shrub, how many berries grow together and at how many places along a twig.
    /// `None` for all other plants.
    pub berries: Option<[u32; 2]>,
    /// The stage of a field plant, by the name that `variant` uses for it. `None` for plants
    /// that have more stages than these.
    pub variant: Option<String>,
    /// The `density` of the plant in full leaf. Flowers and fruit go by it, as they can grow
    /// on bare wood.
    pub full_density: f64,
    /// Length of its leaves on this day, as a share of their full length. Never 0.
    pub leaf_scale: f64,
    /// Whether the `habit` that the recipe asks for leaves the tree without flowers and fruit
    /// all year, as it does for a dead one. The habit of a dated recipe can't tell, because
    /// a natural tree has the habit `winter` while it rests.
    pub barren: bool,
    // Share of the full height.
    height: f64,
    flowers: f64,
    seed: f64,
}

impl Season {
    /// How far the flowers are open, from 0 for none or only buds to 1 at their best.
    #[must_use]
    pub fn open_flowers(&self) -> f64 {
        self.flowers
    }

    /// How much fruit or how many seed heads the plant shows, from 0 for none to 1. It can
    /// have open flowers on the same day.
    #[must_use]
    pub fn ripe_fruit(&self) -> f64 {
        self.seed
    }

    /// Whether the plant shows flowers, buds or seed heads.
    #[must_use]
    pub fn showing(&self) -> bool {
        self.stage == Stage::Bud || self.flowers > 0. || self.seed > 0.
    }

    /// Whether the flowers are over and seed heads have taken their place.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.flowers == 0. && self.seed > 0.
    }

    // Whether a small plant has its leaves, and perhaps buds or flowers, but nothing of last
    // year and no seed heads.
    pub(crate) fn fresh(&self) -> bool {
        let old = self.resting || self.stubble > 0. || self.thatch > 0.;
        !old && !self.rosette && !self.spent()
    }

    // As `showing`, without buds.
    fn open_or_seeding(&self) -> bool {
        self.flowers > 0. || self.seed > 0.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// From autumn to the end of February.
    Winter,
    /// From March until the first shoots.
    Dormant,
    /// Leaves are unfolding.
    Emerging,
    /// In full leaf, with neither flowers nor seed.
    Vegetative,
    Bud,
    /// Flowers are opening or at their best.
    Bloom,
    /// Flowers are past their best.
    Fading,
    Seed,
    /// Leaves are turning.
    Fall,
}

/// What is left of a plant in winter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Winter {
    /// Dead stems.
    Standing,
    /// Nothing but a few dead leaves on the ground.
    Collapses,
    Evergreen,
    /// Some of the leaves.
    SemiEvergreen,
    /// Bare branches.
    Woody,
    WoodyEvergreen,
}

impl Winter {
    /// Whether the plant is a tree or a shrub.
    #[must_use]
    pub fn woody(self) -> bool {
        matches!(self, Self::Woody | Self::WoodyEvergreen)
    }
    /// Whether the plant keeps its leaves, all or some of them.
    #[must_use]
    pub fn green(self) -> bool {
        matches!(
            self,
            Self::Evergreen | Self::SemiEvergreen | Self::WoodyEvergreen
        )
    }
}

/// How a plant of open ground grows and dies back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Habit {
    /// A clump of grass, whose new blades grow through last year's.
    Tussock,
    /// Rooted under water.
    Aquatic,
    /// Flowers along the upper part of the stem.
    Spike,
    /// Tall stems from wet ground.
    Emergent,
    /// Pods that split and let out silky seeds.
    Milkweed,
    Legume,
    /// Dry capsules above a rosette that turns red.
    Capsule,
    /// Feathery seed heads above a low rosette.
    Plume,
    /// Many small heads on the branches at the top.
    Spray,
    /// Flowers early, and falls over once in seed.
    Spring,
    /// Daisies that leave a dark cone.
    Composite,
}

/// How a plant from the farm calendars is treated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Planted {
    Tree,
    Shrub,
    Flower,
    Grass,
    Crop,
}

/// The dates and colours of one species. Days go from 1 to 365. Seed that lasts into the
/// next year ends on an earlier day than it starts.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    emerge: i32,
    /// The first day with all its leaves.
    leafy: i32,
    bud: Option<i32>,
    /// First, best and last day of its flowers.
    bloom: Option<[i32; 3]>,
    seed: Option<[i32; 2]>,
    /// When leaves start to turn, and when they are brightest.
    turn: [i32; 2],
    senesce: Option<i32>,
    winter: Winter,
    /// Share of the full height after 14 days, after 30 days and in flower.
    rise: [f64; 3],
    #[serde(default)]
    flower: String,
    autumn: String,
    dry: String,

    planted: Option<Planted>,
    habit: Option<Habit>,
    #[serde(default)]
    grass: bool,
    #[serde(default)]
    woodland: bool,
    #[serde(default)]
    fern: bool,
    fruit: Option<String>,
    berries: Option<[u32; 2]>,

    // Only a few species have these. `only` and `lists` in `flora/tools/calendar.mjs` say what
    // each one means.
    opens: Option<[i32; 4]>,
    browns: Option<(i32, String)>,
    last_fruit: Option<i32>,
    late_leaves: Option<[i32; 2]>,
    fade: Option<i32>,
    #[serde(default)]
    flush: bool,
    #[serde(default)]
    winter_heads: bool,
    #[serde(default)]
    closes_for_seed: bool,
    #[serde(default)]
    warm_season: bool,
    #[serde(default)]
    green_leaves: bool,
}

impl Row {
    // Whether the flowers are over. Plants without flowers count as past them.
    fn past_bloom(&self, day: i32) -> bool {
        self.bloom.is_none_or(|bloom| day > bloom[2])
    }
    fn seed_end(&self) -> i32 {
        self.seed.map_or(0, |seed| seed[1])
    }
}

/// How far `day` is on its way from `from` to `to`, from 0 to 1.
fn ramp(day: i32, from: i32, to: i32) -> f64 {
    (f64::from(day - from) / f64::from((to - from).max(1))).clamp(0., 1.)
}

/// Mixes two hex colours the way light mixes, and returns a hex colour.
fn mix(a: &str, b: &str, t: f64) -> String {
    // These are the rounded sRGB constants of Three.js. More exact ones would give slightly
    // other colours than ProcThreeTree.
    let linear = |v: f64| {
        if v < 0.04045 {
            v * 0.0773993808
        } else {
            (v * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    };
    let encoded = |v: f64| {
        if v < 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(0.41666) - 0.055
        }
    };
    let (a, b) = (crate::srgb(a).map(linear), crate::srgb(b).map(linear));
    let channel = |i: usize| {
        let value = encoded(a[i] + (b[i] - a[i]) * t) * 255.;
        (value.clamp(0., 255.) + 0.5).floor() as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(0), channel(1), channel(2))
}

/// A number from 0 to 1 that stays the same for one plant all year.
fn gene(seed: u32) -> f64 {
    f64::from(seed.wrapping_mul(2_654_435_761)) / 4_294_967_296.
}

impl Recipe {
    /// Whether the `autumn` setting turns the leaves of this plant. Needles, scales, fern
    /// fronds and the leaves of palms and succulents keep their colour.
    #[must_use]
    pub fn turns_in_autumn(&self) -> bool {
        self.asset.is_empty()
            && self.planes.is_empty()
            && self.species != "Kerda"
            && !matches!(
                self.shape.as_str(),
                "pine"
                    | "needle"
                    | "scale"
                    | "frond"
                    | "pleated"
                    | "sword"
                    | "paddle"
                    | "succulent"
                    | "fern"
            )
    }

    /// Whether a tree of this recipe has no flowers or fruit, because its `habit` leaves it
    /// dead, damaged or bare. On a dated recipe, this goes by the habit before it was dated.
    #[must_use]
    pub fn is_barren(&self) -> bool {
        self.season.as_ref().map_or_else(
            || {
                matches!(
                    self.habit.as_str(),
                    "winter" | "dead" | "charred" | "uprooted"
                )
            },
            |season| season.barren,
        )
    }

    /// Returns the recipe with the height, leaves and colours that the plant has on its `day`,
    /// and with its `season`. Without a day, and for a species without a calendar, that is the
    /// same recipe.
    ///
    /// Use the result to draw the plant, and never save it: it no longer describes the grown
    /// plant, and [`FloraOptions::validate`] may refuse it. It has no day of its own, so
    /// calling this again changes nothing.
    ///
    /// The seed changes how tall some plants are. Equal recipes always give equal results.
    #[must_use]
    pub fn on_its_day(&self) -> Self {
        let (Some(day), Some(row)) = (self.day, CALENDAR.get(&self.species)) else {
            return self.clone();
        };
        let mut recipe = Self {
            day: None,
            cutback: None,
            site_day: None,
            ..self.clone()
        };
        let mut season = Season::on(row, day as i32);
        recipe.height *= season.height;
        Plant { p: self, c: row }.grow(&mut recipe, &mut season);
        season.full_density = self.density;
        season.leaf_scale = recipe.leaf_size / self.leaf_size;
        season.barren = self.is_barren();

        // Flowers and fruit that the recipe adds have the same dates as the species' own.
        match recipe.organ.as_str() {
            "flower" => recipe.organ_density *= season.flowers,
            "fruit" => recipe.organ_density *= season.seed,
            _ => {}
        }
        recipe.season = Some(season);
        recipe
    }
}

impl FloraOptions {
    /// Returns the options with the recipe as the plant looks on its day. See
    /// [`Recipe::on_its_day`], also for what not to do with the result. Its seed is
    /// `default_seed`.
    #[must_use]
    pub fn on_its_day(&self) -> Self {
        let mut options = self.clone();
        options.recipe.seed = self.default_seed;
        options.recipe = options.recipe.on_its_day();
        options
    }
}

impl Season {
    /// What the dates alone say, before anything that sets the species apart.
    fn on(c: &Row, day: i32) -> Self {
        let woody = c.winter.woody();
        let before = day < c.emerge;
        let resting = before || c.senesce.is_some_and(|senesce| day >= senesce);

        // Leaves come out over some weeks. Those of trees fall over some weeks too.
        let leaves = if c.winter.green() {
            1.
        } else if resting {
            0.
        } else {
            let fallen = c
                .senesce
                .filter(|_| woody)
                .map_or(0., |senesce| ramp(day, c.turn[1], senesce).powi(3));
            ramp(day, c.emerge, c.leafy) * (1. - fallen)
        };

        // Flowers open until the best day, and close after it.
        let first = c.bloom.map(|bloom| bloom[0]);
        let bud = c.bud.is_some_and(|bud| day >= bud) && first.is_some_and(|first| day < first);
        let bloom = c.bloom.filter(|b| (b[0]..=b[2]).contains(&day));
        let flowers = match (bloom, c.opens) {
            (None, _) => 0.,
            (_, Some([a, b, c, d])) => ramp(day, a, b).min(1. - ramp(day, c, d)),
            (Some([first, best, last]), _) => {
                ramp(day, first - 2, best).min(1. - ramp(day, best, last + 2))
            }
        };

        // Seed has its own clock, as it may last until the next spring.
        let seed = c.seed.map_or(0., |[first, last]| {
            let next = if last < first { 365 } else { 0 };
            let day = if day < first { day + next } else { day };
            if day <= last + next {
                ramp(day, first - 1, first + 12)
            } else {
                0.
            }
        });

        let stage = if bud {
            Stage::Bud
        } else if let Some([_, best, _]) = bloom {
            if day > best {
                Stage::Fading
            } else {
                Stage::Bloom
            }
        } else if resting {
            if before && day >= 60 {
                Stage::Dormant
            } else {
                Stage::Winter
            }
        } else if day >= c.turn[0] {
            Stage::Fall
        } else if seed > 0. {
            Stage::Seed
        } else if day < c.leafy {
            Stage::Emerging
        } else {
            Stage::Vegetative
        };

        // Height grows in steps between the known days.
        let [two_weeks, month, flowering] = c.rise;
        let age = day - c.emerge;
        let mature = (first.unwrap_or(c.leafy) - c.emerge).max(31);
        let height = if woody || c.winter.green() {
            1.
        } else if resting {
            if c.winter == Winter::Collapses {
                0.015
            } else {
                0.86
            }
        } else if age < 14 {
            0.04 + (two_weeks - 0.04) * f64::from(age) / 14.
        } else if age < 30 {
            two_weeks + (month - two_weeks) * f64::from(age - 14) / 16.
        } else {
            month
                + (flowering - month) * ramp(age, 30, mature)
                + (1. - flowering) * ramp(age, mature, mature + 14)
        };

        Self {
            day,
            stage,
            leaves,
            resting,
            winter: c.winter,
            flower_colour: c.flower.clone(),
            fruit_colour: None,
            dry_colour: c.dry.clone(),
            habit: c.habit,
            woodland: c.woodland,
            fern: c.fern,
            rosette: false,
            runners_only: false,
            spent_stems: false,
            stubble: 0.,
            thatch: 0.,
            lodging: 0.,
            flush: 0.,
            panicle_step: None,
            clusters: false,
            berries: None,
            variant: None,
            full_density: 1.,
            leaf_scale: 1.,
            barren: false,
            height,
            flowers,
            seed,
        }
    }
}

/// The recipe `p` of a fully grown plant and the calendar `c` of its species. The steps below
/// change `q`, the recipe for one day, and `s`, the season.
struct Plant<'a> {
    p: &'a Recipe,
    c: &'static Row,
}

impl Plant<'_> {
    fn is(&self, species: &str) -> bool {
        self.p.species == species
    }

    /// How far leaves have turned in autumn.
    fn turned(&self, s: &Season) -> f64 {
        let turned = ramp(s.day, self.c.turn[0], self.c.turn[1]);
        if s.winter.green() {
            0.25 * turned
        } else {
            turned
        }
    }

    fn grow(&self, q: &mut Recipe, s: &mut Season) {
        match self.c.planted {
            Some(Planted::Tree) => return self.planted_tree(q, s),
            Some(Planted::Shrub) => return self.planted_shrub(q, s),
            Some(_) => return self.planted_in_the_field(q, s),
            None => {}
        }
        if s.winter.green() {
            self.evergreen(q, s);
        } else if s.winter.woody() {
            self.woody(q, s);
        } else {
            self.herbaceous(q, s);
        }
        if self.is("Northern White Cedar") {
            self.cedar(q, s);
        }
        if let Some(fruit) = &self.c.fruit {
            self.fruiting(fruit, q, s);
        }
        if s.woodland {
            self.woodland(q, s);
        }
        if s.fern {
            self.fern(q, s);
        }
        if let Some(habit) = s.habit {
            self.open_ground(habit, q, s);
        }
        if self.c.warm_season && !s.resting && s.day < 155 {
            // At first, new shoots are shorter than last year's cut stems.
            let green = ramp(s.day, 133, 155);
            q.height *= 0.12 + 0.88 * green;
            q.leaf = mix("#958651", &q.leaf, green);
            s.stubble = s.stubble.max(1. - green);
        }
    }

    // Plants of the farm calendars -------------------------------------------------------

    fn planted_tree(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        s.clusters = s.winter != Winter::WoodyEvergreen && p.density > 0.;
        if let (Some(ripe), Some([first, _])) = (&c.fruit, c.seed) {
            s.fruit_colour = Some(mix("#8eab44", ripe, ramp(s.day, first, first + 25)));
        }
        q.density *= s.leaves;
        q.leaf_size *= 0.26 + 0.74 * s.leaves;
        q.leaf = mix(&p.leaf, &c.autumn, self.turned(s));
    }

    fn planted_shrub(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        q.leaf = mix(&p.leaf, &c.autumn, self.turned(s));
        q.density *= s.leaves.max(s.seed).max(s.flowers);
        s.berries = c.berries;
        s.fruit_colour.clone_from(&c.fruit);
        if s.seed > 0. {
            q.tips = c.fruit.clone().unwrap_or_default();
        } else if s.flowers > 0. {
            q.tips.clone_from(&s.flower_colour);
        }
    }

    fn planted_in_the_field(&self, q: &mut Recipe, s: &mut Season) {
        let closed = s.flowers == 0.;
        let variant = if s.winter == Winter::Evergreen && closed {
            "buds"
        } else if s.resting || self.c.past_bloom(s.day) {
            "dry"
        } else if closed {
            "buds"
        } else if s.stage == Stage::Fading && s.flowers < 0.35 {
            "faded"
        } else {
            &self.p.variant
        };
        if variant == "buds" {
            q.tips.clone_from(&q.leaf);
        }
        s.variant = Some(variant.into());
    }

    // Plants of the Michigan calendar ----------------------------------------------------

    fn evergreen(&self, q: &mut Recipe, s: &Season) {
        // Leaves lie down and turn dull while it is cold.
        let cold = if s.day < 175 {
            1. - ramp(s.day, 86, 145)
        } else {
            ramp(s.day, 266, 322)
        };
        q.leaf = mix(&self.p.leaf, &s.dry_colour, cold * 0.48);
        q.height *= 1. - 0.28 * cold;
        if self.is("Christmas Fern") {
            q.height *= 1. - 0.5 * cold;
            q.leaf = mix(&q.leaf, "#826937", cold * 0.8);
        }
        q.tips = if s.flowers > 0. {
            s.flower_colour.clone()
        } else {
            q.leaf.clone()
        };
        if self.is("Pennsylvania Sedge") {
            let flush = ramp(s.day, 78, 102) * (1. - ramp(s.day, 120, 157));
            q.leaf = mix(&q.leaf, "#92ba43", flush);
            q.tips = mix(&q.leaf, "#c89552", cold * (1. - flush));
            q.height *= 1. + 0.35 * flush;
        }
    }

    fn woody(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        // Small, pale leaves come first. A few trees unfold them late.
        let garden = matches!(
            p.species.as_str(),
            "Serviceberry" | "Pagoda Dogwood" | "Common Ninebark"
        );
        let flush = if garden {
            s.leaves *= ramp(s.day, 113, 137);
            ramp(s.day, 119, 145)
        } else {
            ramp(s.day, 111, 147)
        };
        q.leaf_size *= 0.18 + 0.82 * flush;
        q.leaf = mix(&p.leaf, "#a6bf60", 1. - flush);
        if p.turns_in_autumn() {
            q.autumn = self.turned(s);
            q.autumn_colour.clone_from(&c.autumn);
        } else {
            q.leaf = mix(&p.leaf, &c.autumn, self.turned(s));
        }
        q.density *= s.leaves.max(s.flowers).max(s.seed);
        if s.resting && !s.open_or_seeding() {
            // Trees with a habit of their own, such as pollarded ones, keep their shape.
            if p.habit == "natural" {
                q.habit = "winter".into();
            } else {
                q.density = 0.;
            }
        }

        match p.species.as_str() {
            "Common Ninebark" => {
                let dried = if s.day < 80 {
                    1.
                } else {
                    ramp(s.day, 256, 295)
                };
                q.tips = if s.flowers > 0. {
                    "#fff5ec".into()
                } else {
                    mix("#bd4140", &s.dry_colour, dried)
                };
                q.bark_type = "paper".into();
            }
            "Pagoda Dogwood" => {
                q.organ = "native".into();
                q.density *= ramp(s.day, 119, 137);
                q.leaf = mix("#adcb72", "#69964e", flush);
                q.tips = "#fff6da".into();
                q.autumn_colour = "#772d47".into();
            }
            "Serviceberry" => {
                q.organ = "native".into();
                q.tips = if s.seed > 0. {
                    let red = mix("#97ad49", "#c94238", ramp(s.day, 154, 166));
                    mix(&red, "#3c203f", ramp(s.day, 166, 179))
                } else {
                    s.flower_colour.clone()
                };
                q.leaf = mix("#9cb952", "#527e38", flush);
                q.autumn_colour = "#dc5524".into();
                q.leaf_size *= 0.55 + 0.95 * s.leaves;
            }
            _ => {}
        }
    }

    fn herbaceous(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        q.leaf = if s.resting {
            s.dry_colour.clone()
        } else {
            mix(&p.leaf, &c.autumn, self.turned(s))
        };
        if !s.resting && c.flush {
            let growth = ramp(s.day, c.emerge, c.emerge + 12);
            s.flush = growth * (1. - ramp(s.day, 117, 151));
            q.leaf = mix(&q.leaf, "#88b844", s.flush);
            q.height += 0.11 * s.flush;
        }
        if s.winter == Winter::Standing {
            self.standing(q, s);
        }
        q.tips = if s.flowers > 0. {
            p.tips.clone()
        } else if s.seed > 0. {
            mix(&p.tips, &s.dry_colour, s.seed)
        } else {
            q.leaf.clone()
        };
    }

    /// Plants whose dead stems stay up for the winter.
    fn standing(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);

        // Dry heads outlast the seed in them.
        if s.resting && s.day < 100 && c.winter_heads {
            s.seed = 1.;
        }
        if s.seed > 0. && c.closes_for_seed && s.day >= 221 {
            s.flowers = 0.;
        }
        if self.is("Spotted Joe Pye Weed") && s.flowers > 0. {
            s.flowers = (s.flowers * 1.65).min(1.);
        }

        // Old plants draw in as their outer leaves fall over.
        let lodging = if s.day < 180 {
            1. - ramp(s.day, 72, 115)
        } else {
            ramp(s.day, 288, 342)
        };
        if c.grass {
            s.lodging = lodging;
        }
        q.spread *= 1. - lodging * if c.grass { 0.21 } else { 0.34 };
        if s.day < 160 {
            self.last_year(q, s);
        }

        if !s.resting {
            let start = ramp(s.day, c.emerge - 1, c.emerge + 10);
            q.height = p.height
                * if c.grass {
                    0.23 * start + 0.77 * s.height
                } else {
                    s.height.max(0.24 * start)
                };
        }
        self.standing_species(q, s, lodging);
    }

    /// What is left of last year's stems in spring, and how short a cut leaves them.
    fn last_year(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        let site_day = p.site_day.map_or(s.day, |day| day as i32);
        let cutback = p.cutback.map(|day| day as i32);
        let cut = cutback.is_some_and(|cutback| (cutback..190).contains(&site_day));
        if cut {
            s.stubble = 1. - ramp(s.day, 134, 160);
        } else {
            s.thatch = 1. - ramp(s.day, 83, 154);
        }

        // New blades of an uncut grass come up through its short old crown.
        if !cut && !s.resting && c.grass {
            s.stubble = 1. - ramp(s.day, c.emerge, c.emerge + 35);
            s.thatch = 0.;
        }
        if !s.resting {
            return;
        }
        if cut {
            s.seed = 0.;
            q.height = 0.08;
        } else {
            // Clearing takes a week.
            let cleared = cutback
                .filter(|_| p.site_day.is_some())
                .map_or(0., |cutback| ramp(site_day, cutback - 7, cutback));
            q.height = p.height * (0.28 + 0.58 * s.thatch) * (1. - 0.86 * cleared * cleared);
        }
    }

    /// What sets single species with standing stems apart.
    fn standing_species(&self, q: &mut Recipe, s: &mut Season, lodging: f64) {
        let (p, c) = (self.p, self.c);
        let growing = !s.resting;
        let gene = gene(p.seed);
        match p.species.as_str() {
            "Virginia Mountain Mint" if growing => {
                q.height *= 1. + 0.35 * (1. - ramp(s.day, 152, 185));
            }
            "Butterfly Milkweed" => {
                q.spread *= 0.66;
                if s.resting && s.day < 75 && s.stubble == 0. {
                    s.seed = 1.;
                }
            }
            "Prairie Dock" if s.resting => q.leaf = "#574539".into(),
            "Little Bluestem" if growing => {
                // Blue with wax in summer, then wine red, then copper.
                let wax = mix(&p.leaf, "#94a599", 0.26 + 0.34 * gene);
                let wine = mix(&wax, "#943f54", ramp(s.day, 262, 282));
                q.leaf = mix(&wine, &c.autumn, ramp(s.day, 267, 291));
            }
            "Prairie Dropseed" => {
                q.height *= 0.82 + 0.36 * gene;
                s.panicle_step = Some((32. + 31. * gene + 0.5).floor() as u32);
                if growing {
                    let autumn = mix("#be7036", "#e9bb54", gene);
                    q.leaf = mix(&p.leaf, &autumn, self.turned(s));
                }
            }
            _ => {}
        }
        if self.is("Little Bluestem") && growing {
            let bronze = ramp(s.day, 213, 242) * (1. - ramp(s.day, 254, 276));
            q.leaf = mix(&q.leaf, "#a44e3c", 0.54 * bronze);
        }
        if c.grass {
            q.leaf = mix(&q.leaf, "#cfbb93", lodging);
        }
        if s.flush > 0. {
            q.height = q.height.max(0.24 * s.flush);
        }
        if self.is("Prairie Dock") || self.is("Spotted Joe Pye Weed") {
            q.height *= 1. + 0.17 * ramp(s.day, 194, 216) * (1. - ramp(s.day, 260, 298));
        }
        if !c.grass && growing && self.turned(s) > 0. {
            q.leaf = mix(&q.leaf, &s.dry_colour, 0.68 * ramp(s.day, 282, 295));
        }
    }

    fn cedar(&self, q: &mut Recipe, s: &Season) {
        let p = self.p;
        let bronze = if s.day < 175 {
            1. - ramp(s.day, 69, 132)
        } else {
            ramp(s.day, 271, 335)
        };
        let fresh = ramp(s.day, 104, 148) * (1. - ramp(s.day, 157, 191));
        q.height = p.height;
        q.leaf = mix(&p.leaf, "#846438", 0.36 * bronze);
        q.tips = mix(&q.leaf, "#b5ce6c", fresh);
    }

    /// Trees and shrubs that flower and fruit at the ends of their twigs.
    fn fruiting(&self, ripe: &str, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        let witch_hazel = self.is("American Witch-hazel");
        s.clusters = true;
        if c.last_fruit.is_some_and(|last| s.day <= last) {
            s.seed = 1.;
        }

        // Leaves of plants that flower on bare wood come out late.
        if let Some([from, to]) = c.late_leaves {
            s.leaves *= ramp(s.day, from, to);
        }
        if witch_hazel {
            s.leaves *= 1. - ramp(s.day, 289, c.senesce.unwrap_or(365));
        }

        // Last year's fruit is ripe. This year's ripens in a month.
        let first = c.seed.map_or(0, |seed| seed[0]);
        let ripeness = if s.day < first {
            1.
        } else {
            ramp(s.day, first, first + 34)
        };
        s.fruit_colour = Some(mix("#8eab44", ripe, ripeness));

        q.density = p.density * s.leaves;
        q.leaf_size = p.leaf_size * (0.26 + 0.74 * s.leaves);
        let green = if c.green_leaves { "#497135" } else { &p.leaf };
        q.leaf = mix("#a3be61", green, s.leaves);
        if witch_hazel {
            q.leaf = mix(&q.leaf, "#ffce29", self.turned(s));
            q.autumn_colour = "#ffce29".into();
        } else if !p.turns_in_autumn() {
            q.leaf = mix(&q.leaf, &c.autumn, self.turned(s));
        }
    }

    fn woodland(&self, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        if self.is("Wild Blue Phlox")
            && (c.past_bloom(s.day) || c.bud.is_some_and(|bud| s.day < bud))
        {
            s.runners_only = true;
            s.seed = 0.;
            q.height = p.height;
            q.leaf = mix(&p.leaf, "#714139", if s.resting { 0.42 } else { 0.12 });
        }
        if s.winter == Winter::Standing && s.stubble == 0. && (s.resting || c.past_bloom(s.day)) {
            s.seed = 1.;
        }
        if self.is("Virginia Wild Strawberry") && s.day > 248 {
            q.leaf = mix(&q.leaf, &c.autumn, self.turned(s));
        }
        if self.is("Bloodroot") && !s.resting {
            q.height *= 1.18;
        }
        if s.resting && s.winter == Winter::Collapses {
            s.seed = 0.;
        }
        if !s.runners_only && s.winter == Winter::SemiEvergreen && !s.open_or_seeding() {
            q.height *= 0.55 + 0.37 * s.leaves;
            if s.resting {
                q.leaf = mix(&p.leaf, "#773d37", 0.64);
            }
        }

        // Stems sink as they die.
        if let Some(senesce) = c.senesce.filter(|_| !s.resting) {
            let fade = ramp(s.day, senesce - c.fade.unwrap_or(15), senesce);
            q.height *= 1. - fade * 0.67;
            q.leaf = mix(&q.leaf, "#ba944c", fade);
        }
        q.tips = if s.flowers > 0. {
            p.tips.clone()
        } else if s.seed > 0. {
            "#978044".into()
        } else {
            q.leaf.clone()
        };
    }

    fn fern(&self, q: &mut Recipe, s: &Season) {
        let (p, c) = (self.p, self.c);
        let sensitive = self.is("Sensitive Fern");
        if sensitive && !s.resting {
            q.density *= 1.3;
        }
        if !sensitive && let Some(senesce) = c.senesce.filter(|senesce| s.day >= *senesce) {
            q.height = p.height * (0.015 + 0.47 * (1. - ramp(s.day, senesce, 324)));
        }
        if s.resting {
            q.unfurl = 1.;
            if sensitive {
                // Only the stiff fertile fronds stay up.
                q.density *= 0.17;
            }
        } else {
            q.unfurl = ramp(s.day, c.emerge + 8, c.leafy);
            q.height = p.height * (0.16 + 0.84 * ramp(s.day, c.emerge, c.leafy));
        }
        q.tips = match (s.resting, sensitive) {
            (true, _) => s.dry_colour.clone(),
            (false, true) => "#684827".into(),
            (false, false) => "#ba6329".into(),
        };
    }

    fn open_ground(&self, habit: Habit, q: &mut Recipe, s: &mut Season) {
        let (p, c) = (self.p, self.c);
        let bud = c.bud.unwrap_or(0);
        let [seed, seed_end] = [c.seed.map_or(0, |seed| seed[0]), c.seed_end()];
        let sedge = self.is("Tussock Sedge");

        // Leaves at the base come first.
        if self.is("Lanceleaf Coreopsis") && !s.resting && s.day < bud {
            s.rosette = true;
        }
        if self.is("Common Milkweed") && !s.resting {
            // A short shoot in spring, which then grows quickly from June until it flowers.
            q.height =
                0.06 + 0.44 * ramp(s.day, c.emerge, 152) + (p.height - 0.5) * ramp(s.day, 152, 177);
        }
        if let Some((day, brown)) = &c.browns {
            q.leaf = mix(&q.leaf, brown, ramp(s.day, *day, day + 16));
        }
        if habit == Habit::Tussock && !s.resting {
            // New blades grow through last year's, which are tall in a sedge tussock.
            q.height = q.height.max(p.height * if sedge { 0.69 } else { 0.17 });
        }
        if sedge {
            s.spent_stems = s.resting || s.day > seed_end;
        }
        if habit == Habit::Plume {
            if s.day < 99 || s.day > 310 {
                q.height = p.height * 0.61;
                q.leaf = "#915539".into();
            }
            s.rosette = !s.showing();
            q.leaf = mix(&q.leaf, &c.autumn, 0.87 * ramp(s.day, c.turn[0], c.turn[1]));
        }
        if s.winter == Winter::Standing && s.stubble == 0. && (s.resting || c.past_bloom(s.day)) {
            s.seed = 1.;
        }
        if !s.resting {
            self.growing_season(habit, [bud, seed, seed_end], q, s);
        }

        // Every plant keeps its own height, whatever the day.
        if s.stubble == 0. {
            q.height *= 0.91 + 0.18 * gene(p.seed);
        }
    }

    /// Plants of open ground from their first shoots until they die back. `bud`, `seed` and
    /// `seed_end` are the first days of buds and seed, and the last day of seed.
    fn growing_season(
        &self,
        habit: Habit,
        [bud, seed, seed_end]: [i32; 3],
        q: &mut Recipe,
        s: &mut Season,
    ) {
        let (p, c) = (self.p, self.c);
        let flush =
            ramp(s.day, c.emerge, c.emerge + 10) * (1. - ramp(s.day, c.emerge + 20, c.leafy));
        q.leaf = mix(&q.leaf, "#91b855", flush * 0.45);
        q.spread *= 1. + flush * 0.65;
        let low = if habit == Habit::Spray { 22 } else { 34 };
        s.rosette |= s.day < bud.min(c.emerge + low);

        match habit {
            Habit::Milkweed | Habit::Legume => {
                s.rosette = false;
                if self.is("Wild Lupine") {
                    q.height *= 1. - 0.72 * ramp(s.day, seed, seed_end + 14);
                }
            }
            Habit::Emergent => {
                s.rosette = false;
                if self.is("Michigan Lily") {
                    q.height = q.height.max(p.height * 0.81 * ramp(s.day, c.emerge, bud));
                }
            }
            Habit::Spike if s.rosette => {
                let start = ramp(s.day, c.emerge - 1, c.emerge + 4);
                q.height = q.height.max(p.height * 0.18 * start);
                s.rosette = s.day < c.emerge + 20;
            }
            Habit::Spring if c.past_bloom(s.day) => {
                // Empty capsules stay above the runners while their stems fall over.
                s.seed = 1.;
                q.height *= 1. - 0.55 * ramp(s.day, seed_end, c.senesce.unwrap_or(365));
            }
            _ => {}
        }
        if s.flowers > 0. {
            q.tips.clone_from(&s.flower_colour);
        }
        if habit == Habit::Aquatic && s.spent() {
            q.tips = mix(&q.leaf, &s.dry_colour, ramp(s.day, seed + 28, c.turn[0]));
        }
    }
}
