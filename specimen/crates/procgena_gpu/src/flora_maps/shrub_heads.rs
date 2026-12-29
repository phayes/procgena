//! Whole heads of flowers or clusters of fruit that a shrub bears: how each one is built and
//! where it grows. `profiles.json` describes them for each species. ProcThreeTree 2.31.0
//! src/plants/shrub-blooms.js.
use super::blooms::lathe;
use super::flowers::{Flower, flower};
use procgena_flora::{Recipe, Season, profile, seasonal_organs, srgb};
use serde_json::Value;

/// Models that a shrub has of each kind of head. They face up more or less steeply, and differ
/// at random.
const VERSIONS: u32 = 6;

/// Length in metres that a shrub shows for each measured centimetre. Flowers are drawn a
/// little larger than life, so that they still show from a few steps away.
pub(crate) const PER_CENTIMETRE: f64 = 0.0122;
/// Share of a shrub's shoots that reach the outside of the crown, where most flowers open.
pub(crate) const OUTER_SHARE: f64 = 0.42;
/// Room that the last leaves of a shoot take up, as a share of the leaf size.
const LEAF_ROOM: f64 = 0.156 * 0.42;

/// Share of a species' brighter petal colour in that of its open flowers.
const FRESH: f64 = 0.75;

/// How the parts of a head are arranged. The values match the constants in
/// `flora_sprig_heads.wesl`, as those of [`Part`] and [`Outline`] do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Place {
    /// One flower.
    One = 1,
    /// Threads all around a core.
    Ball = 2,
    /// Along a stem.
    Axis = 3,
    /// Threads that cover a thick, round spike.
    Column = 4,
    /// Separate berries on stalks from one point.
    Beads = 5,
    /// Rings of flowers, one above another.
    Whorls = 6,
    /// Over a rounded, flat or pointed surface.
    Head = 7,
    /// Bracts around a cone, a tuft or a dome.
    Goblet = 8,
    /// One fruit, or drupelets that form one.
    Fruit = 9,
    /// Threads that spread from one point.
    Brush = 10,
    /// Along the side branches of a stem.
    Panicle = 11,
    /// The lobes of an open capsule, around its seeds.
    Capsule = 12,
}

/// What a head is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Part {
    /// A flower as `flora_sprig_petals.wesl` models it.
    Flower = 1,
    Ball = 2,
    /// A thin thread, with a dot at its tip if the head has pollen there.
    Thread = 3,
    /// A pointed bract.
    Bract = 4,
}

/// The outline of a spike or of a rounded head.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Outline {
    /// A spike of even width with a pointed tip.
    Even = 0,
    /// A spike that narrows to its tip.
    Cone = 1,
    /// A spike with both ends blunt.
    Blunt = 2,
    /// A spike that is widest in the middle.
    Round = 3,
    Dome = 4,
    Globe = 5,
    /// A head like a pointed cone.
    Spire = 6,
    Flat = 7,
}

/// The flowers or the fruit of a shrub.
struct Organ<'a> {
    style: &'static Value,
    fruit: bool,
    // Whether the shrub bears both flowers and fruit.
    both: bool,
    // The colour of the petals or the fruit, unless they have the recipe's.
    colour: Option<&'a str>,
    // How much of it the shrub shows, from 0 to 1.
    share: f64,
    // Whether the species' woolly spike consists of flowers that show their shape.
    woolly: bool,
}

/// The heads of flowers and fruit that a recipe's shrub bears.
pub(crate) struct ShrubHeads<'a> {
    recipe: &'a Recipe,
    shrub: &'static Value,
    organs: Vec<Organ<'a>>,
    // Its density in full leaf.
    density: f64,
}

/// The parts of one head.
struct Plan {
    place: Place,
    part: Part,
    count: u32,
    // Length of a flower, or diameter of a ball, as a share of the head's length.
    size: f64,
    outline: Outline,
    // The parts in its middle or around its edge.
    extra: Part,
    extras: u32,
}

/// The heads of flowers and fruit of the recipe's shrub, or `None` if it bears none, or its
/// species has flowers with a layout of their own.
///
/// Shrubs drawn with leaf cards never have any. Nor do those whose recipe asks for no flowers,
/// or for other flowers or fruit than the species' own. A shrub with a season has flowers and
/// fruit in the weeks that its calendar gives, whichever of them it shows without a day.
pub(crate) fn shrub_heads(r: &Recipe) -> Option<ShrubHeads<'_>> {
    let shrub = &profile(&r.species)?["shrub"];
    let own_layout = matches!(r.species.as_str(), "Salal" | "Salmonberry");
    let season = r.season.as_ref();
    let density = season.map_or(r.density, |season| season.full_density);
    if !shrub.is_object()
        || own_layout
        || !r.uses_sprigs()
        || r.shape != "bloom"
        || r.organ != "native"
        || density <= 0.
    {
        return None;
    }

    let organs = if let Some(season) = season {
        dated(season, shrub, &r.species)
    } else {
        undated(shrub, &r.species)
    };
    (!organs.is_empty()).then_some(ShrubHeads {
        recipe: r,
        shrub,
        organs,
        density,
    })
}

fn is_woolly(species: &str) -> bool {
    matches!(species, "Leadplant" | "Mexican Bush Sage")
}

/// What a shrub without a day shows. Those grown for their fruit have it instead of their
/// flowers, or beside them.
fn undated(shrub: &'static Value, species: &str) -> Vec<Organ<'static>> {
    let [flower, fruit] = ["flower", "fruit"].map(|key| &shrub["style"][key]);
    let ripe = fruit.is_object() && (fruit["show"] == true || shrub["berries"].is_number());
    let open = flower.is_object() && (!ripe || fruit["both"] == true);
    let both = ripe && open;
    let organ = |style: &'static Value, fruit| Organ {
        style,
        fruit,
        both,
        colour: style["colour"].as_str().filter(|_| both || fruit),
        share: 1.,
        woolly: is_woolly(species),
    };
    let organs = [
        open.then(|| organ(flower, false)),
        ripe.then(|| organ(fruit, true)),
    ];
    organs.into_iter().flatten().collect()
}

/// What a shrub shows in its `season`.
fn dated<'a>(season: &'a Season, shrub: &'static Value, species: &str) -> Vec<Organ<'a>> {
    let seasonal = seasonal_organs(species).and_then(|organs| organs.shrub.as_ref());
    let organ = |key: &str, share: f64, colour: Option<&'a str>| {
        let seasonal = seasonal.map(|style| &style[key]).filter(|s| s.is_object());
        let style = seasonal.unwrap_or(&shrub["style"][key]);
        (share > 0. && style.is_object()).then(|| Organ {
            style,
            fruit: key == "fruit",
            both: false,
            colour: colour.filter(|colour| !colour.is_empty()),
            share,
            woolly: is_woolly(species),
        })
    };
    let organs = [
        organ("flower", season.open_flowers(), Some(&season.flower_colour)),
        organ("fruit", season.ripe_fruit(), season.fruit_colour.as_deref()),
    ];
    organs.into_iter().flatten().collect()
}

/// The colour of a shrub's petals where it differs from the recipe's `tips`, as `#rrggbb`, or
/// `None`. Open petals may be brighter, and they have a colour of their own next to fruit and
/// on a day of the year.
pub(super) fn petal_colour(r: &Recipe) -> Option<String> {
    let heads = shrub_heads(r)?;
    let flower = heads.organs.iter().find(|organ| !organ.fruit)?;
    let own = flower.colour;
    let fresh = flower.style["fresh"].as_str();
    if own.is_none() && fresh.is_none() {
        return None;
    }

    let base = srgb(own.unwrap_or(&r.tips));
    let colour = fresh.map_or(base, |fresh| mixed(base, srgb(fresh), FRESH));
    let [red, green, blue] = colour.map(|v| (255. * v).round() as u8);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}

fn number(v: &Value, default: f64) -> f64 {
    v.as_f64().unwrap_or(default)
}

fn mixed(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

// A colour in linear light.
fn light(srgb: [f64; 3]) -> [f32; 3] {
    srgb.map(|v| {
        let v = v.clamp(0., 1.);
        let v = if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        v as f32
    })
}

// Petals of a cream colour look like cardboard in warm light, so make them whiter.
fn petal(hex: &str) -> [f64; 3] {
    let c = srgb(hex);
    if c.iter().all(|&v| v > 0.78) && c[1] >= c[2] {
        mixed(c, [1.; 3], 0.7)
    } else {
        c
    }
}

impl Organ<'_> {
    fn n(&self, key: &str, default: f64) -> f64 {
        number(&self.style[key], default)
    }

    fn text(&self, key: &str) -> &str {
        self.style[key].as_str().unwrap_or("")
    }

    // Heads that grow together from one place.
    fn together(&self) -> u32 {
        self.n(
            "n1",
            if self.text("place") == "whorls" {
                3.
            } else {
                1.
            },
        ) as u32
    }

    // Places along each shoot where a group of heads may grow.
    fn sites(&self) -> u32 {
        self.n("along", 1.) as u32
    }

    // Shoots of the five on a fork that may flower.
    fn shoots(&self) -> f64 {
        if self.style["along"].is_number() {
            5.
        } else {
            3.
        }
    }

    fn outline(&self) -> Outline {
        match (self.text("place"), self.text("head"), self.text("taper")) {
            ("head", "globe", _) => Outline::Globe,
            ("head", "cone", _) => Outline::Spire,
            ("head", "flat", _) => Outline::Flat,
            ("head", ..) => Outline::Dome,
            (.., "cone") => Outline::Cone,
            (.., "blunt") => Outline::Blunt,
            (.., "round") => Outline::Round,
            _ => Outline::Even,
        }
    }

    // How deep a rounded head is, as a share of half its width.
    fn depth(&self) -> f64 {
        let usual = match self.outline() {
            Outline::Globe => 1.,
            Outline::Spire => 1.7,
            Outline::Flat => 0.3,
            _ => 0.62,
        };
        self.n("depth", usual)
    }

    // The parts of a head at a level of detail, from 0 for the finest to 2.
    fn plan(&self, detail: u32) -> Plan {
        let form = self.text("form");
        let few = |n: f64| {
            // Leave out some of the smallest parts where a shrub has very many.
            let share = [1., 0.8, 0.6][detail as usize];
            if n > 8. {
                (n * share).ceil()
            } else {
                n.round()
            }
            .max(1.) as u32
        };
        let threads = |n: f64| (n as u32).div_ceil(detail + 1);
        let plan = |place, part, count, size| Plan {
            place,
            part,
            count,
            size,
            outline: self.outline(),
            extra: Part::Thread,
            extras: 0,
        };
        let floret = self.n("floret", 0.2);
        match (self.text("place"), form) {
            ("ball", _) => plan(
                Place::Ball,
                Part::Thread,
                threads(2. * self.n("hairs", 90.)),
                1.,
            ),
            ("column", _) => plan(Place::Column, Part::Thread, threads(900.), 1.),
            ("axis", "tube") => plan(Place::One, Part::Flower, 1, 1.),
            ("axis", "brush") => plan(
                Place::Brush,
                Part::Thread,
                threads(2. * self.n("hairs", 30.)),
                1.,
            ),
            ("axis", "panicle") => {
                // The picture of a panicle is flat, so a model needs more branches.
                let branches = 1.6 * self.n("branches", 9.);
                let each = 1. + self.n("forks", 3.).min(4.);
                let count = few(branches) * each as u32 + 1;
                plan(Place::Panicle, Part::Flower, count, self.n("floret", 0.1))
            }
            ("axis", _) => {
                let n = self.n("n", 60.);
                match self.text("kind") {
                    "hair" => plan(Place::Axis, Part::Thread, threads(n), 1.),
                    // Seen close up, these woolly spikes have flowers with a shape.
                    "fluff" if self.woolly => {
                        plan(Place::Axis, Part::Flower, few(0.7 * n), 1.5 * floret)
                    }
                    "fluff" | "berry" => plan(Place::Axis, Part::Ball, few(n), floret),
                    // Flowers open between the bracts.
                    "bract" => Plan {
                        extra: Part::Flower,
                        extras: few(0.25 * n),
                        ..plan(Place::Axis, Part::Bract, few(n), 0.75 * floret)
                    },
                    "bell" | "tube" => plan(Place::Axis, Part::Flower, few(n), 0.85 * floret),
                    "pea" => plan(Place::Axis, Part::Flower, few(n), 0.85 * floret),
                    _ => plan(Place::Axis, Part::Flower, few(n), floret),
                }
            }
            ("beads", _) => {
                let n = (1.25 * self.n("n", 3.)).round().max(1.);
                plan(Place::Beads, Part::Ball, n as u32, 1.)
            }
            ("whorls", "puff") => plan(Place::Whorls, Part::Flower, few(20.), 0.42),
            ("whorls", _) => {
                let n = self.n("n", 14.);
                plan(Place::Whorls, Part::Flower, few(1.4 * n), 1.06 / n.sqrt())
            }
            ("head", _) => self.surface(plan(Place::Head, Part::Flower, 1, 1.), few),
            ("goblet", _) => {
                let bracts = self.n("cards", 7.) * self.n("rows", 2.);
                let each = (0.6 * self.n("n", 5.)).max(1.);
                let second = &self.style["second"];
                let (extra, extras) = match second["form"].as_str() {
                    Some("spike") => (Part::Bract, few(44.)),
                    Some("silk") => (Part::Bract, few(60.)),
                    _ => (Part::Thread, threads(number(&second["hairs"], 90.))),
                };
                Plan {
                    extra,
                    extras,
                    ..plan(
                        Place::Goblet,
                        Part::Bract,
                        (bracts * each).round() as u32,
                        self.n("width", 0.2),
                    )
                }
            }
            (_, "capsule") => Plan {
                extra: Part::Ball,
                extras: 4,
                ..plan(Place::Capsule, Part::Ball, 4, 0.42)
            },
            ("fruit", _) => {
                let n = self.n("n", 1.);
                if n > 1. {
                    plan(Place::Fruit, Part::Ball, few(2. * n), 1.5 / n.sqrt())
                } else {
                    plan(Place::Fruit, Part::Ball, 1, 0.78)
                }
            }
            _ => plan(Place::One, Part::Flower, 1, 1.),
        }
    }

    // Covers a rounded head with florets as large as those in the picture.
    fn surface(&self, plan: Plan, few: impl Fn(f64) -> u32) -> Plan {
        // The width of the picture on each card, whose number is `cards`, in heads.
        let cards = self.n("cards", 9.);
        let patch = 0.5
            * match plan.outline {
                Outline::Spire => 1.2 * (10. / cards).sqrt(),
                Outline::Flat => 1.05 * (9. / cards).sqrt(),
                Outline::Globe => 1.24 * (11. / cards).sqrt(),
                _ => 1.12 * (11. / cards).sqrt(),
            };
        let berry = self.text("form") == "berry";
        let n = self.n("n", 14.);
        let fill = if berry { 0.95 } else { 1.06 };
        // Modelled flowers need a little more size than painted ones to be told apart.
        let open = !berry && self.style["bud"] != true && n < 20.;
        let size = patch * self.n("floret", 1.) * fill / n.sqrt() * if open { 1.25 } else { 1. };

        // The head's surface, which florets cover with some overlap.
        let pi = std::f64::consts::PI;
        let area = 0.25
            * pi
            * match plan.outline {
                Outline::Globe => 3.6,
                Outline::Spire => 0.8 * (1. + 4. * self.depth() * self.depth()).sqrt(),
                Outline::Flat => 1.1,
                _ => 1.8,
            };
        let cover = if self.style["loose"] == true {
            0.8
        } else {
            1.15
        };
        let count = (cover * area / (0.25 * pi * size * size)).min(cards * n);
        let rays = self.n("rays", 0.) as u32;
        Plan {
            // Unopened flowers in the middle of a lacecap are balls too.
            part: if berry || self.style["bud"] == true {
                Part::Ball
            } else {
                Part::Flower
            },
            count: few(count),
            size: if self.style["bud"] == true {
                0.8 * size
            } else {
                size
            },
            extra: Part::Flower,
            extras: rays,
            ..plan
        }
    }
}

/// The words of one organ that [`ShrubHeads::words`] returns: `Head` in
/// `flora_sprig_heads.wesl`.
const WORDS: usize = 48 + 4 * 8;

impl ShrubHeads<'_> {
    /// How many models the shrub's heads need.
    pub fn models(&self) -> u32 {
        VERSIONS * self.organs.len() as u32
    }

    // How large the shrub is, as a share of the species' own size.
    fn grown(&self) -> f64 {
        let r = self.recipe;
        let own = |key: &str| number(&self.shrub[key], 1.);
        // Young leaves are small, but the flowers beside them aren't.
        let leaf_size = r.leaf_size / r.season.as_ref().map_or(1., |season| season.leaf_scale);
        (r.height / own("height")) * (leaf_size / own("leafSize"))
    }

    // Whether these heads also grow along the forks, because no leaves do.
    fn leafless(&self, organ: &Organ) -> bool {
        organ.style["leafless"] == true || self.shrub["bloom"] == "forsythia"
    }

    // The chance that a head grows on a place at the outside of the crown.
    fn odds(&self, organ: &Organ) -> f64 {
        let shoots = number(&self.shrub["branches"], 1.) * number(&self.shrub["forks"], 6.);
        let places = shoots * organ.shoots() * f64::from(organ.sites()) * OUTER_SHARE;
        let sparse = self.recipe.variant == "sparse";
        organ.n("count", 60.) / places
            * (self.density / 1.15)
            * organ.share
            * if sparse { 0.46 } else { 1. }
            * if organ.both { 0.6 } else { 1. }
    }

    /// The most groups of heads that a shrub with so many forks and shoots bears, and about how
    /// many it has.
    pub fn groups(&self, forks: u64, shoots: u64) -> [u64; 2] {
        let mut sum = [0.; 2];
        for organ in &self.organs {
            let bare = self.leafless(organ);
            let shoots = shoots + if bare { 3 * forks } else { 0 };
            let places = shoots as f64 * f64::from(organ.sites());
            let odds = self.odds(organ).min(1.);
            sum[0] += places;
            sum[1] += places * odds * organ.shoots() / 5.;
        }
        sum.map(|n: f64| n.ceil() as u64)
    }

    /// The most triangles in one group of heads at a level of detail, from 0 for the finest to
    /// 2.
    pub fn triangles(&self, detail: u32) -> u64 {
        let flower = flower(self.recipe).map_or(0, |flower| flower.single()[detail as usize]);
        self.organs
            .iter()
            .map(|organ| {
                let plan = organ.plan(detail);
                let each = |part, count: u32| {
                    let shape = match part {
                        Part::Flower => flower,
                        Part::Ball if count <= 4 => lathe(8 - 2 * detail, 9 - 2 * detail),
                        Part::Ball => lathe(5 - detail.min(1), 6 - detail),
                        Part::Thread => 4,
                        Part::Bract => 8,
                    };
                    // Each has a stalk of one strip.
                    u64::from(count) * (shape + 2)
                };
                // A stem of four sides and a core.
                let middle = 2 * 4 + lathe(8, 9);
                u64::from(organ.together())
                    * (middle + each(plan.part, plan.count) + each(plan.extra, plan.extras))
            })
            .max()
            .unwrap_or(0)
    }

    /// The settings that the shaders read, for the shrub's flowers and then its fruit. `detail`
    /// is as for [`triangles`](Self::triangles).
    pub fn words(&self, detail: u32) -> Vec<u32> {
        let mut words = vec![];
        for organ in &self.organs {
            self.pack(organ, detail, &mut words);
        }
        words
    }

    fn pack(&self, organ: &Organ, detail: u32, words: &mut Vec<u32>) {
        let r = self.recipe;
        let s = organ.style;
        let n = |key: &str, default: f64| organ.n(key, default);
        let is = |key: &str| s[key] == true;
        let plan = organ.plan(detail);
        let place = plan.place;
        let axis = organ.text("place") == "axis";
        let head = place == Place::Head;
        let hang = s["hang"].as_f64();
        let along = s["along"].is_number();
        let together = organ.together();

        // Sizes, in metres and then in heads.
        let size = n("cm", 5.) * PER_CENTIMETRE * self.grown();
        // Modelled leaves would cut through broad flowers that stand as close as those of
        // ProcThreeTree.
        let broad = place == Place::One && !axis && !s["lift"].is_number();
        let clear = LEAF_ROOM * r.height * r.leaf_size / size;
        let clear = clear + if broad { (0.8 * clear).min(0.25) } else { 0. };
        let lift = n("lift", 0.) + if along || hang.is_some() { 0. } else { clear };
        let many = together > 1;
        let start = match place {
            Place::Ball if many => 0.3,
            Place::Ball => 0.4,
            Place::Beads => 0.45,
            Place::Head if plan.outline == Outline::Globe => 0.4,
            Place::Head => 0.125,
            Place::One if !axis && many => n("gather", 0.55),
            Place::One if !axis => 0.12,
            _ => 0.,
        };
        // Spikes start on the shoot itself unless they have a stalk of their own.
        let start = match place {
            _ if axis && s["stand"].is_number() && hang.is_none() => clear * n("stand", 0.),
            _ if axis && organ.text("form") != "tube" => 0.,
            Place::Column | Place::Whorls | Place::Fruit | Place::Capsule => 0.,
            _ => lift + start,
        };
        let shift = match (hang, along) {
            (Some(_), false) => clear * n("stand", 1.3),
            (_, true) if !is("hug") => 0.8 * clear,
            _ => 0.,
        };

        // The way that heads point.
        let (rise, lean, fan) = match place {
            Place::Ball => (n("rise", 0.6), 1., 0.8),
            Place::Column => (1., n("lean", 0.12), 0.),
            Place::Beads => (hang.map_or(n("rise", 1.), |hang| -hang), 0.7, 0.),
            Place::Whorls => (1., 0.18, 0.),
            Place::Head if hang.is_some() => (-1., 0., 0.),
            Place::Head => (n("rise", 1.1), 0.55, 0.),
            Place::Goblet => (1.1, 0.5, 0.),
            Place::Fruit | Place::Capsule => (-hang.unwrap_or(0.7), 0.5, 0.75),
            _ if axis => (
                hang.map_or(n("rise", 1.), |hang| -hang),
                n("lean", 0.35),
                n("fan", 0.6),
            ),
            _ => (n("rise", 0.35), 1., 0.75),
        };

        // Flowers are measured across, but tubes and bells along their length.
        let kind = organ.text("kind");
        let long = organ.text("form") == "tube"
            || matches!(kind, "bell" | "tube" | "fluff" | "bract")
            || (place == Place::Whorls && organ.text("form") == "puff");
        let span = flower(r).map_or(1., |flower| f64::from(flower.span(long)));
        let bits = |v: f64| (v as f32).to_bits();
        let flags = [
            is("leader"),
            along,
            is("around"),
            is("even"),
            self.leafless(organ),
            organ.fruit,
            is("sided"),
            kind == "pea",
            // Loose spikes need no core, and the flowers of a lacecap are flat already.
            matches!(plan.outline, Outline::Globe | Outline::Dome) && head && !is("loose"),
            matches!(kind, "bell" | "tube"),
        ]
        .into_iter()
        .enumerate()
        .fold(0, |all, (i, flag)| all | u32::from(flag) << i);

        let first = words.len();
        words.extend([
            place as u32,
            plan.part as u32,
            plan.count,
            together,
            plan.extras,
            plan.extra as u32,
            plan.outline as u32,
            flags,
            organ.sites(),
        ]);
        let second = &s["second"];
        words.extend(
            [
                self.odds(organ),
                size,
                n("seat", 1.),
                shift,
                n("clear", 0.) * r.height,
                n("apart", 0.) * size,
                n("tone", 1.5) / 1.5,
                rise,
                lean,
                if many { fan } else { 0. },
                if axis && many { n("vary", 0.3) } else { 0. },
                start,
                if place == Place::Ball { 0.5 } else { 0. },
                n("pedicel", 0.),
                n("w", 0.5),
                plan.size,
                1. / span,
                organ.depth(),
                n("foot", if place == Place::Panicle { 0.2 } else { 0.12 }),
                n("nod", 1.),
                n("splay", 0.7),
                n("hook", 0.03),
                n("coreSize", 0.42),
                // Threads thinner than this would flicker.
                n("hair", if place == Place::Brush { 0.03 } else { 0.02 }).max(0.008),
                n("pin", 0.),
                n("open", 0.9),
                n("pitch", 1.15),
                n("forks", 3.).min(4.),
                n("climb", 0.55),
                n("fan", 1.45),
                number(&second["scale"], n("dome", 0.6)),
                n("rows", 2.),
                n("young", 0.45),
                if place == Place::Whorls { 0.34 } else { 0. },
                if place == Place::Panicle {
                    n("stalk", 0.02)
                } else {
                    n("axis", 0.022)
                },
                n("gapEvery", 0.),
                // The colours start at a multiple of 16 bytes.
                0.,
                0.,
                0.,
            ]
            .map(bits),
        );

        // The colours, each with 1 if the head has it.
        let tips = petal(&r.tips);
        let base = organ.colour.map_or(tips, petal);
        let named = |key: &str| s[key].as_str().map(petal);
        let base = named("fresh").map_or(base, |fresh| mixed(base, fresh, FRESH));
        let dark = |c: [f64; 3], share: f64| c.map(|v| v * share);
        let green = dark(mixed(srgb(&r.leaf), srgb("#8d9a4e"), 0.35), 1.05);
        let inner = named("inner").unwrap_or_else(|| dark(base, 0.82));
        let colours = [
            Some(base),
            Some(inner),
            Some(named("core").unwrap_or(if place == Place::Column {
                dark(base, 0.6)
            } else {
                inner
            })),
            Some(named("stem").unwrap_or(green)),
            Some(match second["colour"].as_str() {
                Some(hex) => petal(hex),
                None if place == Place::Capsule => srgb("#ff7a12"),
                None => base,
            }),
            Some(named("anther").unwrap_or_else(|| {
                if kind == "hair" {
                    dark(base, 1.1)
                } else {
                    srgb("#f3d36a")
                }
            })),
            named("top"),
            Some(named("gap").unwrap_or_else(|| dark(base, 0.62))),
        ];
        for colour in colours {
            let [r, g, b] = colour.map_or([0.; 3], light);
            words.extend([r, g, b, f32::from(colour.is_some())].map(f32::to_bits));
        }
        debug_assert_eq!(words.len(), first + WORDS);
    }

    /// The flower of a shrub on its day, if its species has none of its own.
    pub fn dated_flower(&self) -> Option<Flower> {
        self.recipe.season.as_ref()?;
        let organ = self.organs.iter().find(|organ| !organ.fruit)?;
        Some(Flower::usual(organ.text("form") == "tube"))
    }

    /// Whether the shrub bears flowers, with or without fruit.
    pub fn flower(&self) -> bool {
        self.organs.iter().any(|organ| !organ.fruit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flora_maps::flowers::Form;

    // Every built-in shrub with heads needs a model of its flowers if they consist of any, and
    // can't also have a tree's clusters of large fruit, whose models have the same numbers.
    #[test]
    fn heads_have_flowers_to_show() {
        let mut faults = vec![];
        let mut shrubs = 0;
        for entry in crate::test_library::library().entries("flora") {
            let recipe = crate::test_library::flora(&entry.key);
            let r = &recipe.flora.recipe;
            let Some(heads) = shrub_heads(r) else {
                continue;
            };
            shrubs += 1;
            let needs = heads.organs.iter().any(|organ| {
                let plan = organ.plan(0);
                plan.part == Part::Flower || (plan.extra == Part::Flower && plan.extras > 0)
            });
            let form = flower(r).map(|flower| flower.form);
            if needs && matches!(form, None | Some(Form::Burst | Form::Petal)) {
                faults.push(format!("{}: {form:?}", entry.key));
            }
            if crate::flora_maps::harvest(r).is_some() {
                faults.push(format!("{}: clusters of fruit too", entry.key));
            }
        }
        assert!(shrubs > 100, "{shrubs}");
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}
