//! Whole heads of flowers or fruit that a tree carries: how each head is built and where the
//! heads grow. `profiles.json` describes them for each species.
use procgena_flora::{Recipe, Stage, profile, seasonal_organs, srgb};
use serde_json::Value;

/// How the flowers of a head are arranged. The values match the constants in
/// `flora_sprig_blooms.wesl`, as those of [`Kind`], [`Style`] and [`Lathe`] do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Head {
    /// One flower on a stalk.
    One = 1,
    /// Stalks that spread from one point into a globe.
    Ball = 2,
    /// Stalks that spread from one point to a level top.
    Flat = 3,
    /// Flowers along a stem.
    Spike = 4,
    /// A spike that is wide at its foot and narrow at its tip.
    Cone = 5,
    /// Fingers or strings of beads that bend over by their weight.
    Mop = 6,
}

/// One flower or fruit of a head.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Kind {
    /// Separate petals around a centre with stamens.
    Open = 1,
    /// Petals joined into a bell or trumpet.
    Bell = 2,
    /// The curved claw of a coral tree.
    Sabre = 3,
    Pea = 4,
    /// Two lips on a short tube.
    Lipped = 5,
    /// A tiny flat flower.
    Floret = 6,
    /// A ball of threads.
    Puff = 7,
    Fruit = 8,
    /// Two papery bracts around a dark ball.
    Veil = 9,
}

/// The outline of a petal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Style {
    Round = 0,
    Notch = 1,
    Claw = 2,
    Strap = 3,
    Point = 4,
}

/// The outline of a round fruit or of the core of a spike.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Lathe {
    Ball = 0,
    Nut = 6,
    Star = 7,
    Cylinder = 5,
    Acorn = 9,
}
impl Lathe {
    /// Triangles of a shape with this outline and so many sides.
    fn triangles(self, sides: u32) -> u64 {
        let rows = match self {
            Self::Ball | Self::Star => 4,
            Self::Nut | Self::Cylinder | Self::Acorn => 5,
        };
        lathe(rows, sides)
    }
}

/// Triangles of a shape turned about its axis, with a point at each end and `rows` points
/// from one to the other.
pub(super) fn lathe(rows: u32, sides: u32) -> u64 {
    u64::from(2 * (rows - 2) * sides)
}

/// The way that heads face. The values match the constants in `flora_blooms.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Pose {
    Out = 0,
    Sun = 1,
    Up = 2,
    Down = 3,
    Plumb = 4,
    Hang = 5,
    Droop = 6,
}

/// The heads of flowers or fruit that a recipe's tree carries.
pub(crate) struct Bloom<'a> {
    spec: &'a Value,
    recipe: &'a Recipe,
    /// How far the flowers are open or the fruit has grown, from 0 to 1. `None` if the tree
    /// shows neither on its day.
    open: Option<f64>,
    /// The colour of heads whose description has none.
    season_colour: Option<&'a str>,
}

/// Whether the recipe's tree carries whole heads of flowers or fruit as sprigs. A tree with a
/// season does so all year, even on days without flowers or fruit.
///
/// Trees drawn with leaf cards never do. Nor do those whose recipe asks for no flowers, or for
/// flowers, fruit or cones that aren't the species' own.
pub(crate) fn blooms(r: &Recipe) -> bool {
    heads(r).is_some()
}

/// The heads of flowers or fruit that the recipe's tree shows, or `None` where [`blooms`] is
/// false and on days without any.
pub(crate) fn bloom(r: &Recipe) -> Option<Bloom<'_>> {
    heads(r).filter(|bloom| bloom.open.is_some())
}

fn heads(r: &Recipe) -> Option<Bloom<'_>> {
    // On its day, a tree can have heads that its profile lacks.
    let mut spec = &profile(&r.species)?["bloom"];
    let mut open = Some(1.);
    let mut season_colour = None;
    if let Some(season) = &r.season {
        let organs = seasonal_organs(&r.species);
        let budding = season.stage == Stage::Bud;
        let flowers = season.open_flowers();
        open = (budding || flowers > 0.).then_some(flowers);
        if let Some(heads) = organs.and_then(|organs| organs.heads.as_ref()) {
            spec = heads;
            season_colour = Some(season.flower_colour.as_str());
        }
        if let Some(fruit) = organs.and_then(|organs| organs.fruit_heads.as_ref())
            && open.is_none()
            && season.ripe_fruit() > 0.
        {
            spec = fruit;
            open = Some(season.ripe_fruit());
            season_colour = season.fruit_colour.as_deref();
        }
        open = open.filter(|_| !r.is_barren());
    }
    if !spec.is_object() || !r.uses_sprigs() {
        return None;
    }
    let organ = if spec["organ"].is_object() {
        "flower"
    } else {
        "native"
    };
    // Heads marked `shaped` only show among the leaf shapes that have flowers. A recipe that
    // gives the tree another leaf shape has none.
    let flowering = matches!(
        r.shape.as_str(),
        "bloom"
            | "flame"
            | "magnolia"
            | "floss"
            | "redbud"
            | "raceme"
            | "brush"
            | "silk"
            | "wattle"
            | "firebush"
            | "rhododendron"
    );
    let shown = r.organ == organ && (flowering || spec["shaped"] != true);
    shown.then_some(Bloom {
        spec,
        recipe: r,
        open,
        season_colour,
    })
}

/// Red, green and blue in linear light.
pub(super) fn linear(hex: &str) -> [f32; 3] {
    srgb(hex).map(|v| {
        let v = if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        v as f32
    })
}

/// Shades that the flowers of one head may take in turn.
const SHADES: usize = 5;
/// Words in the settings that [`Bloom::words`] returns: `Bloom` in `flora_sprig_blooms.wesl`.
const WORDS: usize = 76 + 4 * (13 + SHADES);

/// Share of the light that the whitest petals reflect. Any more would hide their folds.
const WHITEST: f32 = 0.8;

/// The most sides around a tube, stalk or round core, and the points along it.
const STALK: u64 = 2 * 4;

impl Bloom<'_> {
    fn number(&self, key: &str, default: f64) -> f64 {
        self.spec[key].as_f64().unwrap_or(default)
    }

    fn text(&self, key: &str) -> &str {
        self.spec[key].as_str().unwrap_or("")
    }

    fn head(&self) -> Head {
        match self.text("head") {
            "ball" => Head::Ball,
            "flat" => Head::Flat,
            "spike" => Head::Spike,
            "cone" => Head::Cone,
            "mop" => Head::Mop,
            _ => Head::One,
        }
    }

    fn kind(&self) -> Kind {
        match self.text("kind") {
            "bell" => Kind::Bell,
            "sabre" => Kind::Sabre,
            "pea" => Kind::Pea,
            "lipped" => Kind::Lipped,
            "floret" => Kind::Floret,
            "puff" => Kind::Puff,
            "fruit" => Kind::Fruit,
            "veil" => Kind::Veil,
            _ => Kind::Open,
        }
    }

    fn style(&self) -> Style {
        match self.text("style") {
            "notch" => Style::Notch,
            "claw" => Style::Claw,
            "strap" => Style::Strap,
            "point" => Style::Point,
            _ => Style::Round,
        }
    }

    fn lathe(&self, key: &str) -> Lathe {
        match self.text(key) {
            "nut" => Lathe::Nut,
            "star" => Lathe::Star,
            "cylinder" => Lathe::Cylinder,
            "acorn" => Lathe::Acorn,
            _ => Lathe::Ball,
        }
    }

    // How many flowers and fruit the recipe asks for, and how large they are, both relative to
    // the species' own.
    fn scale(&self) -> [f64; 2] {
        let own = &self.spec["organ"];
        let share = |value: f64, key: &str| own[key].as_f64().map_or(1., |own| value / own);
        [
            share(self.recipe.organ_density, "density"),
            share(self.recipe.organ_size, "size"),
        ]
    }

    // The colour of the petals, and whether the recipe leaves it as the species has it.
    fn colour(&self) -> (&str, bool) {
        if let Some(colour) = self.season_colour.filter(|_| self.spec["colour"].is_null()) {
            return (colour, true);
        }
        let own = self.spec["colour"].as_str();
        let (chosen, native) = if let Some(colour) = self.spec["organ"]["colour"].as_str() {
            (self.recipe.organ_colour.as_str(), Some(colour))
        } else {
            (self.recipe.tips.as_str(), self.spec["tips"].as_str())
        };
        match (own, native) {
            // Without a colour for the tips, the recipe can't change the species' own.
            (Some(own), None) => (own, true),
            (Some(own), Some(native)) if chosen.eq_ignore_ascii_case(native) => (own, true),
            _ => (chosen, false),
        }
    }

    // Flowers in a head at each level of detail.
    fn count(&self, detail: u32) -> u32 {
        let n = self.number("n", 1.) as u32;
        if detail == 2 && n > 8 {
            (3 * n).div_ceil(5)
        } else {
            n
        }
    }

    // Threads of a flower that has `n` at the finest level of detail.
    fn threads(n: f64, detail: u32) -> u32 {
        (n as u32).div_ceil(detail + 1)
    }

    // Sides around a shape that has `n` at the finest level of detail.
    fn sides(n: u32, detail: u32) -> u32 {
        (2 * n / (2 + detail)).max(3)
    }

    /// Share of the leaves that the tree goes without while it flowers. On its day, a tree has
    /// the leaves of that day instead.
    pub fn leafless(&self) -> f64 {
        if self.recipe.season.is_some() {
            0.
        } else {
            self.number("bare", 0.)
        }
    }

    // How many heads the tree carries compared with others. Heads can grow on bare wood.
    fn fullness(&self) -> f64 {
        let density = match &self.recipe.season {
            Some(season) => season.full_density,
            None => self.recipe.density,
        };
        density.min(1.4)
    }

    // Length of a head as a share of its full length, and how much further its petals fold up
    // than those of an open flower. Buds are small and closed.
    fn growth(&self) -> [f64; 2] {
        let open = self.open.unwrap_or(0.);
        [0.4 + 0.6 * open, (1. - 2. * open).max(0.)]
    }

    /// The most heads on a tree with so many leafy shoots, main limbs and trunks, and about
    /// how many it has.
    pub fn heads(&self, shoots: u64, limbs: u64, trunks: u64) -> [u64; 2] {
        let rate = self.scale()[0] * self.fullness();
        if rate <= 0. {
            return [0; 2];
        }
        // Each place gets up to one more, as the fraction is rounded at random. Moving heads
        // from inner shoots to outer ones keeps their sum.
        let places = [
            ("per", shoots),
            ("wood", limbs),
            ("apex", trunks),
            ("trunk", 1),
        ];
        [1., 0.].map(|more| {
            places
                .iter()
                .map(|&(key, places)| (self.number(key, 0.) * rate, places as f64))
                .filter(|&(each, _)| each > 0.)
                .map(|(each, places)| ((each + more) * places).ceil() as u64)
                .sum()
        })
    }

    /// How many different heads the tree carries. Branched ones differ the most.
    pub fn versions(&self) -> u32 {
        if self.head() == Head::Cone { 3 } else { 1 }
    }

    /// Triangles of one head at a level of detail, from 0 for the finest to 2.
    pub fn triangles(&self, detail: u32) -> u64 {
        let sides = |n| Self::sides(n, detail);
        let count = |key: &str| self.number(key, 0.);
        let threads = |n| u64::from(Self::threads(n, detail));
        let fine = self.spec["fine"] == true && detail == 0;
        // Two halves with five rows of points, or one piece with three.
        let petal = if fine { 18 } else { 5 };
        let petals = u64::from(self.number("petals", 5.) as u32);
        let boss = self.spec["boss"].is_string();
        let n = u64::from(self.count(detail));
        let tube = 2 * u64::from(sides(7));

        if self.head() == Head::Mop {
            let steps = self.number("steps", 12.) as u64;
            let berries = count("berries") > 0.;
            let around = if berries { 3 } else { 6 };
            let bead = if berries { lathe(4, sides(6)) } else { 0 };
            return STALK + n * steps * (2 * around + bead);
        }

        let flower = match self.kind() {
            Kind::Open => {
                let whorls = u64::from(self.number("whorls", 1.) as u32);
                petals * whorls * petal
                    + if count("tube") > 0. { tube } else { 0 }
                    + if boss { lathe(4, sides(7)) } else { 0 }
                    + threads(count("stamens"))
            }
            Kind::Bell => {
                let lobes = if self.number("lobes", 5.) > 0. { 5 } else { 0 };
                8 * u64::from(sides(15)) + lobes * petal + if boss { lathe(4, 4) } else { 0 }
            }
            Kind::Sabre => 2 * u64::from(sides(6)) + petal,
            Kind::Pea => lathe(5, sides(5)) + 4 * petal,
            Kind::Lipped => tube + 4 * petal,
            Kind::Floret => petals * petal + if boss { lathe(4, 4) } else { 0 },
            Kind::Puff => {
                let core = if count("core") > 0. {
                    lathe(6, sides(10))
                } else {
                    0
                };
                threads(self.number("hairs", 24.)) + core
            }
            Kind::Fruit => {
                self.lathe("profile")
                    .triangles(sides(self.number("sides", 12.) as u32))
                    + if boss { lathe(4, sides(6)) } else { 0 }
            }
            Kind::Veil => 2 * petal + lathe(4, sides(9)),
        };
        let structure = STALK
            + if self.spec["solid"].is_string() {
                self.lathe("solid").triangles(sides(14))
            } else {
                0
            }
            + if self.spec["sepals"].is_string() {
                5 * petal
            } else {
                0
            };
        let stalk = if self.head() == Head::One { 0 } else { STALK };
        structure + n * (flower + stalk)
    }

    /// The settings that the flower shaders read. `detail` is as for
    /// [`triangles`](Self::triangles).
    pub fn words(&self, detail: u32) -> Vec<u32> {
        let r = self.recipe;
        let f = |key: &str, default: f64| (self.number(key, default) as f32).to_bits();
        let bits = |v: f64| (v as f32).to_bits();
        let head = self.head();
        let kind = self.kind();
        let count = self.count(detail);
        let [grown, closed] = self.growth();
        let season = r.season.as_ref();
        let leaf_size = r.leaf_size / season.map_or(1., |season| season.leaf_scale);
        // Fewer flowers and threads are larger ones.
        let fuller = |all: f64, kept: u32| (all / f64::from(kept.max(1))).sqrt();
        let hub = matches!(head, Head::Ball | Head::Flat);
        let stem = self.number("stem", if hub { 0.3 } else { 0.2 });
        let stem_width = match head {
            Head::One => 0.016,
            Head::Mop => 0.03,
            _ => 0.014,
        };
        let spread = match head {
            Head::Mop => 0.7,
            _ if hub => 0.3,
            _ => 0.1,
        };
        let size = if head == Head::Mop { 0.03 } else { 0.4 };
        let boss_size = self.number("bossSize", if kind == Kind::Fruit { 0.2 } else { 0.16 });
        let stamens = Self::threads(self.number("stamens", 0.), detail);
        let hairs = Self::threads(self.number("hairs", 24.), detail);
        let lean = self.number("lean", 0.4);
        let wide = match kind {
            Kind::Sabre => 0.17,
            Kind::Pea => 0.52,
            _ => 0.42,
        };
        let pose = match self.text("pose") {
            "sun" => Pose::Sun,
            "up" => Pose::Up,
            "down" => Pose::Down,
            "plumb" => Pose::Plumb,
            "hang" => Pose::Hang,
            "droop" => Pose::Droop,
            _ => Pose::Out,
        };
        let round = |default: u32| Self::sides(self.number("sides", default.into()) as u32, detail);

        let mut words = vec![
            // The head.
            head as u32,
            kind as u32,
            count,
            self.style() as u32,
            f("r", spread),
            bits(self.number("f", size) * fuller(self.number("n", 1.), count)),
            bits(stem),
            f("stemWidth", stem_width),
            f("cover", 0.8),
            f("rise", 0.3),
            f("from", 0.2),
            f("end", 0.96),
            f("taper", 0.35),
            f("shrink", 0.35),
            bits(lean),
            f("leanTip", lean),
            f("spin", -1.),
            f("sag", 1.),
            f("berries", 0.),
            self.number("steps", 12.) as u32,
            if self.spec["solid"].is_string() {
                1 + self.lathe("solid") as u32
            } else {
                0
            },
            f("unit", 1.),
            // Petals and the middle of the flower.
            self.number("petals", 5.) as u32,
            self.number("whorls", 1.) as u32,
            f("wide", wide),
            bits(self.number("cup", 0.3) + closed),
            f("curl", 0.),
            f("fold", 0.18),
            f("clawAt", 0.35),
            f("tube", 0.),
            f("bore", 0.09),
            bits(boss_size),
            f("bossHeight", boss_size),
            f("bossAt", 0.06),
            f("stamen", 0.4),
            f("stamenSpread", 0.24),
            bits(self.number("stamenWidth", 0.035) * fuller(self.number("stamens", 0.), stamens)),
            stamens,
            // Bells and other joined petals.
            f("long", 2.),
            f("lip", 1.),
            f("throat", 0.6),
            f("waist", 0.4),
            f("lobe", 0.75),
            f("lobeCup", 0.15),
            u32::from(self.number("lobes", 5.) > 0.),
            f("eyeReach", 1.),
            f("arch", 0.55),
            f("keelLength", 0.74),
            // Balls of threads, and fruit.
            hairs,
            bits(self.number("hair", 0.05) * fuller(self.number("hairs", 24.), hairs)),
            f("core", 0.),
            f("hairCover", 1.),
            self.lathe("profile") as u32,
            round(12),
            f("shade", 0.82),
            f("girth", 1.),
            self.number("ribs", 0.) as u32,
            f("rib", 0.12),
            self.spec["shades"].as_array().map_or(0, Vec::len) as u32 * u32::from(self.colour().1),
            u32::from(self.spec["fine"] == true && detail == 0),
        ];
        debug_assert_eq!(words.len(), 60);

        // Where the heads grow.
        let [rate, larger] = self.scale();
        let rate = rate * self.fullness();
        let pair = |key: &str, default: [f64; 2]| {
            [0, 1].map(|i| bits(self.spec[key][i].as_f64().unwrap_or(default[i])))
        };
        let (petal, own) = self.colour();
        let pale = self.number("pale", 0.) as f32;
        let petal = linear(petal).map(|v| v + (1. - v) * pale);
        let brightest = petal.into_iter().fold(0.05, f32::max);
        words.extend([
            pose as u32,
            bits(r.height / 10. * leaf_size * self.number("size", 1.) * larger * grown),
            f("light", 1.),
            (WHITEST / brightest).to_bits(),
        ]);
        words.extend(["per", "wood", "apex", "trunk"].map(|key| bits(self.number(key, 0.) * rate)));
        words.extend(pair("along", [0.88, 1.]));
        words.extend(pair("apexAt", [0.93, 0.965]));
        words.extend([
            f("outer", 0.),
            f("crest", 0.),
            self.versions(),
            bits(season.map_or(0., |_| grown)),
        ]);
        debug_assert_eq!(words.len(), 76);

        // Colours, whose fourth number is 0 for a part that the flower doesn't have.
        let calyx = linear("#6d4a30");
        let ripe = self.number("calyx", 0.35) as f32;
        let calyx = [0, 1, 2].map(|i| calyx[i] + (petal[i] - calyx[i]) * ripe);
        let mut paint = |colour: Option<[f32; 3]>| {
            let [r, g, b] = colour.unwrap_or_default();
            words.extend([r, g, b, f32::from(colour.is_some())].map(f32::to_bits));
        };
        let named = |key: &str| self.spec[key].as_str().map(linear);
        paint(Some(petal));
        paint(Some(named("stalk").unwrap_or_else(|| linear(&r.leaf))));
        paint(named("eye"));
        paint(named("boss"));
        // The threads of a ball have the petals' colour at their tips too.
        let pollen = if kind == Kind::Puff {
            petal
        } else {
            linear("#ffc94a")
        };
        paint(Some(named("anther").unwrap_or(pollen)));
        paint(named("filament"));
        paint(named("marked"));
        paint(named("tubeColour"));
        paint(named("keel"));
        paint(named("sepals"));
        paint(named("core0"));
        paint(named("core1"));
        paint(Some(calyx));
        for i in 0..SHADES {
            // A recipe's own colour replaces every shade.
            paint(self.spec["shades"][i].as_str().filter(|_| own).map(linear));
        }
        debug_assert_eq!(words.len(), WORDS);
        words
    }
}
