//! Packs the plan of a field plant for the GPU, and works out how much space the plant
//! needs from the plan itself. Placing, shaping and all random variation stay on the GPU.
//!
//! The records follow the constants in `flora_plan_data.wesl`, word for word.
use glam::DVec3;
use procgena_flora::plan::{
    Amount, Basal, Branches, DayColours, Dye, Flower, FlowerColours, Head, HeadType, Layout, Leaf,
    Part, PartKind, Plan, Ribbon, Shade, Sheet, Shoots, Spread, StemLeaves, TierLeaf, Tiers, Tint,
    Tuft, Vary,
};
use procgena_flora::{Habit, Recipe, Season, Stage as DayStage, Winter, profile, srgb};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::ops::{Add, AddAssign, Mul};

/// The most mesh columns that a surface can have: a constant of `flora_plan_surfaces.wesl`,
/// less one.
const MOST_COLUMNS: u32 = 80;
/// The most points that a stem or tube can have: another constant of that file.
const MOST_KNOTS: u32 = 24;
/// Size of `Piece` and `Stem` in `flora_plan_data.wesl`.
pub(super) const PIECE_BYTES: u64 = 112;
pub(super) const STEM_BYTES: u64 = 64;

/// A plan for one recipe, ready for the GPU.
pub(super) struct Packed {
    pub words: Vec<u32>,
    /// The kind of a plan with a [`Layout`].
    pub layout: Option<&'static str>,
    /// Whether the plant has to be measured before it is drawn, see [`Layout::measured`].
    pub measured: bool,
    /// The number of records that the shader keeps, one for each stem or leafy shoot.
    pub stems: u32,
    /// Stems and leaves at the base, each of which bends as one.
    pub limbs: u32,
    /// The most that the plant can need, whatever its seed.
    pub space: Space,
}

/// The number of pieces of a plant and of vertices to draw them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Space {
    pub pieces: u64,
    pub vertices: u64,
}
impl Space {
    /// One piece that is a mesh of `rows` by `columns` squares.
    fn grid(rows: u32, columns: u32) -> Self {
        Self {
            pieces: 1,
            vertices: 6 * u64::from(rows) * u64::from(columns),
        }
    }
    /// The larger of two alternatives.
    fn or(self, other: Self) -> Self {
        Self {
            pieces: self.pieces.max(other.pieces),
            vertices: self.vertices.max(other.vertices),
        }
    }
}
impl Add for Space {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            pieces: self.pieces + other.pieces,
            vertices: self.vertices + other.vertices,
        }
    }
}
impl AddAssign for Space {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}
impl Mul<u64> for Space {
    type Output = Self;
    fn mul(self, n: u64) -> Self {
        Self {
            pieces: n * self.pieces,
            vertices: n * self.vertices,
        }
    }
}

/// How far the recipe's stage takes a plant from fresh leaves and open flowers.
struct Stage {
    in_bud: bool,
    seed: bool,
    fade: f64,
}

/// The name of the plant's stage: the one of its day, or else the recipe's variant.
fn stage_name(recipe: &Recipe) -> &str {
    let season = recipe.season.as_ref();
    season
        .and_then(|season| season.variant.as_deref())
        .unwrap_or(&recipe.variant)
}

/// The season of a plant that goes by it instead of by the name of a stage.
fn own_season(recipe: &Recipe) -> Option<&Season> {
    let season = recipe.season.as_ref();
    season.filter(|season| season.variant.is_none())
}

impl Stage {
    fn of(recipe: &Recipe) -> Self {
        // Such a plant has its seed heads and its colours from elsewhere.
        if let Some(season) = own_season(recipe) {
            return Self {
                in_bud: season.stage == DayStage::Bud,
                seed: false,
                fade: 0.,
            };
        }
        let variant = stage_name(recipe);
        let seed = matches!(variant, "dry" | "ripe");
        Self {
            in_bud: matches!(variant, "buds" | "young"),
            seed,
            fade: match variant {
                _ if seed => 0.8,
                "faded" => 0.45,
                _ => 0.,
            },
        }
    }
}

const LEAF_STRAW: &str = "#b4924f";
const PETAL_STRAW: &str = "#d8b98a";
const STEM_STRAW: &str = "#a98a50";
/// Stalks without a colour of their own are this much paler than the leaves.
const PALE_STALK: (&str, f64) = ("#a9bd6c", 0.25);

fn linear(hex: &str) -> DVec3 {
    let channel = |v: f64| {
        if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    DVec3::from(srgb(hex).map(channel))
}

/// The usual angles of a leaf, which depend on what carries it.
#[derive(Clone, Copy)]
struct Usual {
    pitch: f64,
    stir: f64,
    droop: f64,
    roll: f64,
}
const ON_STEM: Usual = Usual {
    pitch: 0.4,
    stir: 0.3,
    droop: 0.6,
    roll: 0.5,
};
const IN_FAN: Usual = Usual {
    pitch: 0.3,
    stir: 0.3,
    droop: 0.5,
    roll: 0.5,
};
const ON_RACHIS: Usual = Usual {
    pitch: 0.,
    stir: 0.3,
    droop: 0.4,
    roll: 0.3,
};
const ON_TWIG: Usual = Usual {
    pitch: 0.,
    stir: 0.4,
    droop: 0.4,
    roll: 0.5,
};

/// A record under construction.
#[derive(Default)]
struct Record(Vec<u32>);
impl Record {
    fn int(mut self, value: impl Into<u32>) -> Self {
        self.0.push(value.into());
        self
    }
    fn real(mut self, value: f64) -> Self {
        self.0.push((value as f32).to_bits());
        self
    }
    fn reals(self, values: impl IntoIterator<Item = f64>) -> Self {
        values.into_iter().fold(self, Self::real)
    }
    fn colour(self, colour: DVec3) -> Self {
        self.reals(colour.to_array())
    }
}

struct Packer<'a> {
    recipe: &'a Recipe,
    plan: &'static Plan,
    stage: Stage,
    leaf: DVec3,
    petal: DVec3,
    core: DVec3,
    stem: DVec3,
    words: Vec<u32>,
    /// Where each amount is, so that equal ones share their words.
    amounts: HashMap<[u32; 4], u32>,
}

fn whole(value: f64) -> u32 {
    value as u32
}
/// JavaScript's `Math.round`.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The colours of the petals and of the middle of flowers on a day. `usual` holds those of the
/// living plant.
fn flowers_on(day: &DayColours, season: &Season, leaf: DVec3, usual: [DVec3; 2]) -> [DVec3; 2] {
    let dry = linear(&season.dry_colour);
    let (colours, otherwise) = if season.stage == DayStage::Bud {
        (&day.bud, [leaf, usual[1]])
    } else if season.open_flowers() > 0. {
        (&day.open, usual)
    } else if !season.spent() {
        // There are no flowers, but some grasses have stems of last year.
        (&NO_COLOURS, usual)
    } else if season.resting {
        (&day.winter, [dry; 2])
    } else {
        (&day.seed, [dry; 2])
    };

    let dyed = |dye: &Option<Dye>, i: usize| match dye {
        Some(Dye::Full(colour)) => linear(colour),
        Some(Dye::Mixed(colour, share)) => usual[i].lerp(linear(colour), *share),
        None => otherwise[i],
    };
    let mut petal = dyed(&colours.petal, 0);
    if let Some(lodged) = &day.lodged {
        petal = petal.lerp(linear(lodged), season.lodging);
    }
    let mut core = dyed(&colours.core, 1);
    if let Some(unripe) = day.unripe.as_ref().filter(|_| season.open_flowers() > 0.) {
        core = linear(unripe).lerp(core, season.ripe_fruit().min(1.));
    }
    [petal, core]
}
/// No colours of its own.
const NO_COLOURS: FlowerColours = FlowerColours {
    petal: None,
    core: None,
};

/// What a plan for the days of the year asks to know about the day, by the names of its
/// numbers.
fn day_numbers(season: &Season, seed: u32) -> [(&'static str, f64); 19] {
    let yes = |on: bool| f64::from(u8::from(on));
    [
        ("day", season.day.into()),
        ("opened", season.open_flowers()),
        ("seeded", season.ripe_fruit()),
        ("resting", yes(season.resting)),
        ("rosetted", yes(season.rosette)),
        ("runners", yes(season.runners_only)),
        ("budding", yes(season.stage == DayStage::Bud)),
        ("fades", yes(season.stage == DayStage::Fading)),
        ("evergreen", yes(season.winter.green())),
        ("collapses", yes(season.winter == Winter::Collapses)),
        ("woodland", yes(season.woodland)),
        ("openGround", yes(season.habit.is_some())),
        ("capsules", yes(season.habit == Some(Habit::Capsule))),
        ("spentStems", yes(season.spent_stems)),
        ("stubble", season.stubble),
        ("thatch", season.thatch),
        ("lodging", season.lodging),
        (
            "panicleStep",
            season.panicle_step.map_or(0., |step| step.into()),
        ),
        ("start", f64::from(seed) % TAU),
    ]
}

/// The recipe as a mesh, or `None` for a species without a plan.
pub(super) fn pack(recipe: &Recipe) -> Option<Packed> {
    let plan = recipe.plan()?;
    let mut stage = Stage::of(recipe);
    let mut straw = [LEAF_STRAW, PETAL_STRAW, STEM_STRAW];
    if let Some(fading) = &plan.fading {
        let dry_petal = fading.dry_petal.as_ref().filter(|_| stage.seed);
        let petal = dry_petal.unwrap_or(&fading.petal);
        straw = [&fading.leaf, petal, &fading.core];
        stage.fade = match stage_name(recipe) {
            "faded" => fading.amount,
            "ripe" => fading.ripe.unwrap_or(stage.fade),
            "dry" => fading.dry.unwrap_or(stage.fade),
            _ => 0.,
        };
    }
    let fading = plan.fading.as_ref();
    let petal_fade = stage.fade * fading.and_then(|f| f.petal_share).unwrap_or(1.);
    let fade = stage.fade;
    let faded = |colour: DVec3, straw: &str| colour.lerp(linear(straw), fade);
    let [mut petal, mut core] = [
        linear(&recipe.tips),
        plan.core.as_deref().map_or(DVec3::ZERO, linear),
    ];
    if let (Some(day), Some(season)) = (&plan.day, own_season(recipe)) {
        [petal, core] = flowers_on(day, season, linear(&recipe.leaf), [petal, core]);
    }
    let mut packer = Packer {
        recipe,
        plan,
        leaf: faded(linear(&recipe.leaf), straw[0]),
        petal: petal.lerp(linear(straw[1]), petal_fade),
        core: if plan.core.is_some() {
            faded(core, straw[2])
        } else {
            core
        },
        stem: DVec3::ZERO,
        stage,
        words: vec![0; HEADER],
        amounts: HashMap::new(),
    };
    let dry_stem = fading.and_then(|fading| fading.dry_stem.as_ref());
    let dry_stem = dry_stem.filter(|_| stage_name(recipe) == "dry");
    packer.stem = if let Some(stem) = dry_stem.or(plan.stem.as_ref()) {
        packer.mixed(stem)
    } else {
        let stem = plan.stem_colour.as_deref().map(linear);
        stem.unwrap_or(packer.pale_stalk())
            .lerp(linear(STEM_STRAW), packer.stage.fade)
    };
    Some(match (&plan.layout, &plan.tiers) {
        (Some(layout), _) => packer.layout(layout),
        (_, Some(tiers)) => packer.tiers(tiers),
        _ => packer.plant(),
    })
}

/// Words of the record of the plant itself, at the start.
const HEADER: usize = 42;
/// Words of the record of a part of a flower.
const PART: usize = 69;

/// Where the records are that the plant's own record points to.
#[derive(Default)]
struct Links {
    basal: u32,
    leaves: u32,
    arms: u32,
    head: u32,
    arm_head: u32,
    tiers: u32,
    /// Whether the stems carry nothing, so that they are left out.
    bare: bool,
}

impl Packer<'_> {
    /// How crowded the plant is.
    fn density(&self) -> f64 {
        let crowding = match self.recipe.variant.as_str() {
            "sparse" => self.plan.thin.unwrap_or(0.5),
            "peak" => self.plan.crowd.unwrap_or(1.5),
            _ => 1.,
        };
        self.recipe.density * crowding
    }
    fn tuft(&self) -> Option<&'static Tuft> {
        self.plan.layout.as_ref()?.tuft.as_ref()
    }
    fn measured(&self) -> bool {
        self.plan.layout.as_ref().is_some_and(|l| l.measured)
    }
    /// Number of stems or, for a tuft, of leaves.
    fn stems(&self) -> u32 {
        if self.measured() {
            return whole(self.plan.stems.unwrap_or(1.));
        }
        let density = self.density();
        if let Some(tuft) = self.tuft() {
            let more = if self.recipe.variant == "lush" {
                tuft.lush[0]
            } else {
                1.
            };
            let count = self.plan.stems.unwrap_or(0.) * density * more;
            if tuft.rounded && density > 0. {
                js_round(count).max(1.) as u32
            } else {
                count.ceil() as u32
            }
        } else if density > 0. {
            js_round(self.plan.stems.unwrap_or(5.) * density).max(1.) as u32
        } else {
            0
        }
    }

    /// Number of flower heads of a tuft.
    fn tuft_heads(&self) -> u32 {
        self.tuft().map_or(0, |tuft| {
            let more = match self.recipe.variant.as_str() {
                "lush" => tuft.lush[1],
                "seeded" => tuft.seeded,
                _ => 1.,
            };
            // The seasons of other tufts only change how these look.
            let season = self.recipe.season.as_ref();
            let showing = season
                .filter(|_| self.plan.layout.as_ref().is_some_and(|l| l.kind == "sward"))
                .map_or(1., |season| season.open_flowers().max(season.ripe_fruit()));
            let count = tuft.heads * self.density() * more * showing;
            if tuft.rounded {
                js_round(count) as u32
            } else {
                count.ceil() as u32
            }
        })
    }

    /// Number of leafy shoots of a tuft.
    fn leafy_shoots(&self) -> u32 {
        self.tuft().map_or(0, |tuft| {
            let more = if self.recipe.variant == "lush" {
                tuft.shoots.lush
            } else {
                1.
            };
            (tuft.shoots.count * self.density() * more).ceil() as u32
        })
    }

    fn plant(mut self) -> Packed {
        let (recipe, plan) = (self.recipe, self.plan);
        let cover = &profile(&recipe.species).unwrap()["cover"];
        let height = cover["height"].as_f64().unwrap();

        // Stems and basal leaves.
        let density = self.density();
        let stems = self.stems();
        let rosette = |set: &Basal| js_round(set.n * density.min(1.6)).max(1.) as u32;
        let basal: u32 = plan.basal.iter().map(rosette).sum();

        // The records of the parts, and the space they take.
        let mut space = Space::default();
        let mut sets = Record::default();
        for set in &plan.basal {
            let (leaf, size) = self.leaf(&set.leaf, ON_STEM, true);
            space += size * u64::from(rosette(set));
            let fan = if set.leaf.petiole.is_some() {
                0.35
            } else {
                0.5
            };
            sets = sets
                .int(rosette(set))
                .int(whole(set.crowns.unwrap_or(1.)))
                .real(set.fan.unwrap_or(fan))
                .real(set.ring.unwrap_or(0.004))
                .real(set.lift.unwrap_or(0.001 * height))
                .int(leaf);
        }
        let mut links = Links {
            basal: self.append(sets),
            ..Default::default()
        };
        let [steps, sides] = self.stem_grid();
        let mut stem = Space::grid(steps, sides);
        // Until its first buds, the topmost leaf ends a stem.
        let flowering =
            own_season(recipe).is_none_or(|season| self.stage.in_bud || season.open_flowers() > 0.);
        let topmost = (plan.leaves.iter())
            .map(|rank| rank.at.unwrap_or(rank.to))
            .fold(0., f64::max);
        let climb = if flowering || topmost == 0. {
            1.
        } else {
            topmost.recip()
        };
        let mut ranks = Record::default();
        for rank in &plan.leaves {
            let (record, size) = self.rank(rank, climb);
            stem += size;
            ranks = ranks.int_all(record);
        }
        links.leaves = self.append(ranks);
        links.bare = !flowering && topmost == 0.;
        if let Some(top) = plan.head.as_ref().filter(|_| flowering) {
            let size;
            (links.head, size) = self.head(top, 1.);
            stem += size;
            if let Some(branches) = &plan.branches {
                let size;
                (links.arms, links.arm_head, size) = self.branches(branches, top, links.head);
                stem += size;
            }
        }
        space += stem * u64::from(stems);
        self.finish(height, stems + basal, links, space)
    }

    /// Pieces along a stem and around it.
    fn stem_grid(&self) -> [u32; 2] {
        let steps = whole(self.plan.steps.unwrap_or(8.));
        assert!(steps < MOST_KNOTS);
        [steps, whole(self.plan.sides.unwrap_or(6.))]
    }

    /// Writes the plant's own record. Lengths in the plan are for a plant of this `height`.
    fn finish(mut self, height: f64, limbs: u32, links: Links, space: Space) -> Packed {
        let (recipe, plan) = (self.recipe, self.plan);
        let cover = &profile(&recipe.species).unwrap()["cover"];
        let stems = self.stems();
        let [steps, sides] = self.stem_grid();
        let bud = u32::from(self.stage.in_bud);
        let picture = 2 * u32::from(plan.leaf_picture);
        let rests = 4 * u32::from(plan.tiers.is_none() && plan.layout.is_none());
        let ripeness = match stage_name(recipe) {
            "ripe" => 8,
            "dry" => 16,
            _ => 0,
        };
        let crowd = match recipe.variant.as_str() {
            "lush" => 32,
            "sparse" => 64,
            "peak" => 128,
            _ => 0,
        };
        let measured = 256 * u32::from(self.measured());
        let cactus = 512 * u32::from(plan.layout.as_ref().is_some_and(|l| l.cactus));
        let resting = recipe.season.as_ref().is_some_and(|season| season.resting);
        let dated = 2048 * u32::from(recipe.season.is_some()) + 4096 * u32::from(resting);
        let stretched_layout = plan.layout.as_ref().filter(|l| l.stretched);
        let stretched = 1024 * u32::from(stretched_layout.is_some());
        let stature = match stretched_layout {
            Some(layout) if recipe.variant == "young" => layout.young.unwrap_or(1.),
            Some(_) => 1.,
            None => plan.stature.unwrap_or(0.9),
        };
        // How much wider than usual a measured plant is.
        let breadth = match recipe.variant.as_str() {
            "compact" => 0.67,
            "spreading" => 1.42,
            _ => 1.,
        };
        let drift = match (&plan.layout, &plan.tiers) {
            (Some(layout), _) => layout.drift,
            (_, Some(_)) => 0.19,
            _ => 0.2,
        };
        let header = Record::default()
            .real(height)
            .real(if self.measured() {
                breadth
            } else {
                cover["spread"].as_f64().unwrap()
            })
            .int(stems)
            .int(bud | picture | rests | ripeness | crowd | measured | cactus | stretched | dated)
            .real(stature)
            .real(plan.uneven.unwrap_or(0.32))
            .real(if links.bare {
                0.
            } else {
                plan.girth.unwrap_or(0.002)
            })
            .real(plan.fine.unwrap_or(0.5))
            .real(plan.root.unwrap_or(0.12))
            .real(plan.splay.unwrap_or(0.5))
            .real(plan.bow.unwrap_or(0.08))
            .real(plan.curl.unwrap_or(1.3))
            .real(plan.wave.unwrap_or(0.))
            .real(plan.creep.unwrap_or(0.))
            .real(plan.arch.unwrap_or(0.))
            .int(steps)
            .int(sides)
            .int(whole(plan.sterile.unwrap_or(0.)))
            .colour(self.stem)
            .colour(self.petal)
            .colour(self.leaf)
            .int(links.basal)
            .int(plan.basal.len() as u32)
            .int(links.leaves)
            .int(plan.leaves.len() as u32)
            .int(links.arms)
            .int(links.head)
            .int(links.arm_head)
            .real(if recipe.variant == "windswept" {
                drift
            } else {
                0.
            })
            .int(links.tiers)
            .colour(self.core)
            .real(self.stage.fade)
            .int(self.tuft_heads())
            .int(self.leafy_shoots());
        self.words[..HEADER].copy_from_slice(&header.0);
        let stems = stems.max(self.leafy_shoots());
        Packed {
            layout: plan.layout.as_ref().map(|layout| {
                if plan.day.is_some() {
                    assert_eq!(layout.kind, "herbs", "a shader for the days of the year");
                    // In the order of the habits in plan-herbs.mjs.
                    match layout.numbers["habit"] as u32 {
                        0 => "dated_herbs",
                        1 => "dated_tufts",
                        2 => "dated_understories",
                        3 => "dated_milkweeds",
                        4..=6 => "dated_groves",
                        habit => panic!("no shader for the habit {habit}"),
                    }
                } else {
                    layout.kind.as_str()
                }
            }),
            measured: self.measured(),
            words: self.words,
            stems,
            limbs: if stems > 0 { limbs } else { 0 },
            space: if stems > 0 { space } else { Space::default() },
        }
    }

    // Layouts ----------------------------------------------------------------------------

    /// Puts the numbers, blades, colours and tables of a layout right after the plant's own
    /// record, each group in the order of the names. `flora_plan_values` has their places.
    fn layout(mut self, layout: &Layout) -> Packed {
        let mut numbers = layout.numbers.clone();
        let mut colours = layout.colours.clone();
        if self.plan.day.is_some()
            && let Some(season) = own_season(self.recipe)
        {
            for (name, value) in day_numbers(season, self.recipe.seed) {
                *numbers.get_mut(name).expect("a number for the day") = value;
            }
            colours.insert("dry".into(), season.dry_colour.clone());
        }
        self.append(Record::default().reals(numbers.into_values()));
        let links = self.words.len();
        self.words.resize(links + layout.blades.len(), 0);
        for colour in colours.values() {
            self.append(Record::default().colour(linear(colour)));
        }
        for table in layout.tables.values() {
            self.append(Record::default().reals(table.iter().copied()));
        }
        for (i, blade) in layout.blades.values().enumerate() {
            self.words[links + i] = self.ribbon(blade).0;
        }

        let stems = self.stems();
        let most = |[plant, stem]: [u64; 2]| plant + stem * u64::from(stems);
        let mut space = Space {
            pieces: most(layout.space.pieces),
            vertices: most(layout.space.vertices),
        };
        let heads = self.tuft_heads();
        let mut height = if layout.metres {
            let cover = &profile(&self.recipe.species).unwrap()["cover"];
            cover["height"].as_f64().unwrap()
        } else {
            1.
        };
        if let Some(tuft) = &layout.tuft {
            let head = Space {
                pieces: tuft.pieces,
                vertices: tuft.vertices,
            };
            let shoot = Space {
                pieces: tuft.shoots.pieces,
                vertices: tuft.shoots.vertices,
            };
            space += head * u64::from(heads) + shoot * u64::from(self.leafy_shoots());
            if self.recipe.variant == "short" {
                height /= tuft.short;
            }
        }
        let limbs = stems + self.leafy_shoots() + heads;
        self.finish(height, limbs, Links::default(), space)
    }

    // Tiers ------------------------------------------------------------------------------

    fn tiers(mut self, tiers: &Tiers) -> Packed {
        // The parts of a tier.
        let flower = self.plan.flower.as_ref().expect("a flower for the tiers");
        let collar = Flower {
            r: 1.,
            open: tiers.collar.clone(),
            closed: vec![],
            seed: vec![],
        };
        let has_collar = !tiers.collar.is_empty();
        let bloom = self.flower_space(flower);
        let side = whole(tiers.side);
        let mut tier = if side > 0 {
            bloom * u64::from(2 * side)
        } else {
            (Space::grid(1, 4) + bloom) * 2
        };
        if has_collar {
            tier += self.flower_space(&collar);
        }

        // Stems and shoots: a piece of stem below every node, with leaves or flowers.
        let [n, pairs, leafy] = [tiers.n, tiers.pairs, tiers.leafy].map(|n| whole(n).into());
        let (leaf, blade) = self.tier_leaf(&tiers.leaf);
        let shoot =
            |pairs: u64| Space::grid(1, 4) * (pairs + n) + blade * (2 * (pairs + leafy)) + tier * n;
        let stems = u64::from(self.stems());
        let with_shoots = match tiers.shoots {
            Shoots::None => 0,
            Shoots::First => stems.min(1),
            Shoots::Half => stems.div_ceil(2),
            Shoots::All => stems,
        };
        let mut space = shoot(pairs) * stems + shoot(3) * (2 * with_shoots);
        let mut rosette = 0;
        if let Some(leaf) = &tiers.rosette {
            let blade;
            (rosette, blade) = self.tier_leaf(leaf);
            space += blade * (8 * stems);
        }
        if tiers.runners {
            space += (Space::grid(1, 4) * 2 + blade) * stems;
        }

        let collar = if has_collar { self.flower(&collar) } else { 0 };
        let flower = self.flower(flower);
        let record = Record::default()
            .reals([tiers.n, tiers.size, tiers.height])
            .int(whole(tiers.pairs))
            .reals([tiers.gap, tiers.foot, tiers.reach])
            .int(tiers.dark)
            .int(leaf)
            .int(whole(tiers.leafy))
            .int(rosette)
            .int(tiers.runners)
            .int(tiers.shoots as u32)
            .int(collar)
            .int(side)
            .int(tiers.facing as u32)
            .reals(tiers.closed)
            .reals(tiers.lift)
            .int(flower);
        assert_eq!(record.0.len(), 21);
        let links = Links {
            tiers: self.append(record),
            ..Default::default()
        };
        let limbs = self.stems();
        self.finish(1., limbs, links, space)
    }

    fn tier_leaf(&mut self, leaf: &TierLeaf) -> (u32, Space) {
        let (blade, space) = self.ribbon(&leaf.blade);
        let record = Record::default()
            .reals([leaf.len, leaf.width, leaf.petiole, leaf.stand, leaf.arch])
            .reals([leaf.scale, leaf.taper, leaf.gain, leaf.core])
            .int(blade);
        (self.append(record), space + Space::grid(1, 4))
    }

    fn ribbon(&mut self, ribbon: &Ribbon) -> (u32, Space) {
        let or = |value: Option<f64>, usual: f64| value.unwrap_or(usual);
        let space = ribbon_space(ribbon);
        let [rows, cols] = ribbon_grid(ribbon);
        let tip = ribbon.tip.as_ref();
        let record = Record::default()
            .real(or(ribbon.shape, 0.72))
            .real(or(ribbon.flare, 0.))
            .real(or(ribbon.fold, 0.18))
            .real(or(ribbon.ripple, 0.))
            .real(or(ribbon.serration, 0.))
            .real(or(ribbon.notch, 0.))
            .int(rows)
            .int(cols)
            .int(whole(or(ribbon.panel, 0.)))
            .int(tip.is_some())
            .colour(tip.map_or(DVec3::ZERO, |tip| self.mixed(tip)))
            .real(or(ribbon.teeth, 0.))
            .int(ribbon.margin.is_some())
            .colour((ribbon.margin.as_ref()).map_or(DVec3::ZERO, |margin| self.mixed(margin)));
        (self.append(record), space)
    }

    /// Adds a record to the end, and returns where it starts.
    fn append(&mut self, record: Record) -> u32 {
        let at = self.words.len() as u32;
        self.words.extend(record.0);
        at
    }

    /// The largest value of a factor that varies by `range` around 1.
    fn most(&self, range: f64) -> f64 {
        1. + 0.5 * range * self.recipe.variation
    }

    fn pale_stalk(&self) -> DVec3 {
        self.leaf.lerp(linear(PALE_STALK.0), PALE_STALK.1)
    }

    /// The colour with this name, or with this code such as `#ffcc4a`.
    fn named(&self, name: &str) -> DVec3 {
        match name {
            "petal" => self.petal,
            "leaf" => self.leaf,
            "stem" => self.stem,
            "core" => self.core,
            "bud" if self.stage.in_bud => self.stem,
            "bud" => self.petal.lerp(self.stem, 0.4),
            "young" if self.stage.in_bud => self.leaf,
            "young" => self.petal,
            hex => linear(hex),
        }
    }
    /// The colour that is mixed into another.
    fn mixer(&self, tint: &Tint) -> DVec3 {
        tint.mix
            .as_deref()
            .map_or(DVec3::ZERO, |mix| self.named(mix))
    }
    /// A colour without the one that is mixed into it.
    fn colour(&self, tint: &Tint) -> DVec3 {
        let colour = self.named(&tint.of);
        let fade = if tint.fades { self.stage.fade } else { 0. };
        colour.lerp(linear(PETAL_STRAW), fade) * tint.gain
    }
    /// A colour with the least of the one that is mixed into it.
    fn mixed(&self, tint: &Tint) -> DVec3 {
        self.colour(tint).lerp(self.mixer(tint), tint.amount[0])
    }

    // Leaves -----------------------------------------------------------------------------

    fn sheet(&mut self, sheet: &Sheet) -> (u32, Space) {
        let shade = self.shades(&sheet.shade);
        let or = |value: Option<f64>, usual: f64| value.unwrap_or(usual);

        // The outline starts at the notch, so its first point is counted once.
        let points = sheet.outline.as_deref().unwrap_or_default();
        let outline = points
            .iter()
            .flat_map(|q| [q[0], q[1], q.get(2).copied().unwrap_or(0.)]);
        let outline = Record::default().reals(outline);
        let outline = if points.is_empty() {
            0
        } else {
            self.append(outline)
        };
        let widest = points.iter().map(|q| q[0]).fold(0., f64::max);
        let low = points.iter().map(|q| q[1]).fold(f64::MAX, f64::min);
        let high = points.iter().map(|q| q[1]).fold(f64::MIN, f64::max);

        // The mesh.
        let lobes = whole(or(sheet.lobes, 0.));
        let thick = or(sheet.thick, 0.);
        let [rows, cols] = if !points.is_empty() {
            [whole(or(sheet.rings, 3.)), 2 * points.len() as u32 - 2]
        } else {
            let rows = if lobes > 0 {
                4 * lobes
            } else {
                whole(or(sheet.rows, 7.))
            };
            let cols = whole(or(sheet.cols, 2.));
            [rows, if thick > 0. { 6 } else { cols }]
        };
        assert!(cols <= MOST_COLUMNS, "a leaf needs {cols} columns");

        let edge = sheet.edge.as_deref();
        let record = Record::default()
            .real(or(sheet.w, 0.01))
            .int(sheet.shape.map_or(0, |shape| shape as u32))
            .int(rows)
            .int(cols)
            .real(or(sheet.fold, 0.16))
            .int(lobes)
            .real(or(sheet.depth, 0.6))
            .real(or(sheet.sweep, 0.6))
            .real(or(sheet.teeth, 0.))
            .int(whole(or(sheet.panel, 0.)))
            .real(or(sheet.ripple, 0.))
            .real(thick)
            .real(or(sheet.notch, 0.))
            .real(or(sheet.fringe, 0.))
            .int(edge.is_some())
            .colour(edge.map_or(DVec3::ZERO, linear))
            .int(outline)
            .int(points.len() as u32)
            .real(or(sheet.cup, 0.12))
            .real(or(sheet.nerve, 0.))
            .int(sheet.palmate)
            .real(or(sheet.width, 1.))
            .real(or(sheet.wave, 0.))
            .reals([widest, low, high - low])
            .int(shade)
            .int(sheet.shade.len() as u32);
        assert_eq!(record.0.len(), 30);
        (self.append(record), Space::grid(rows, cols))
    }

    fn shades(&mut self, shades: &[Shade]) -> u32 {
        let mut record = Record::default();
        for shade in shades {
            let tint = shade.colour.as_ref();
            let scale = |i: usize| shade.scale.get(i).copied().unwrap_or(0.);
            let ramp = shade.ramp.unwrap_or([1., 0., 0., 0.]);
            record = record
                .int(shade.pattern.map_or(0, |pattern| pattern as u32))
                .int(tint.is_some())
                .colour(tint.map_or(DVec3::ZERO, |tint| self.mixed(tint)))
                .reals(ramp)
                .real(shade.strength.unwrap_or(1.))
                .reals(shade.t.unwrap_or([-1., 9.]))
                .reals(shade.x.unwrap_or([-1., 9.]))
                .reals([0, 1, 2, 3].map(scale));
        }
        assert_eq!(record.0.len(), 18 * shades.len());
        self.append(record)
    }

    /// Packs a leaf. `grounded` is for leaves that grow from the ground.
    fn leaf(&mut self, leaf: &Leaf, usual: Usual, grounded: bool) -> (u32, Space) {
        let or = |value: Option<f64>, usual: f64| value.unwrap_or(usual);
        let rank = whole(or(leaf.rank, 1.));
        let [pairs, inner] = [or(leaf.pairs, 3.), or(leaf.inner, 3.)].map(whole);
        let fan = whole(or(leaf.fan, 0.));
        let (sheet, blade) = self.sheet(&leaf.sheet);

        // The leaflets, and the angles of the leaf that carries them.
        let mut angles = usual;
        let mut leaflet = 0;
        let mut form = 0;
        let mut space = blade;
        if let Some(part) = &leaf.leaflet {
            let place = match (fan, rank) {
                (1.., _) => IN_FAN,
                (_, 2..) => ON_TWIG,
                _ => ON_RACHIS,
            };
            let one;
            (leaflet, one) = self.leaf(part, place, false);
            if fan > 0 {
                form = 1;
                space = one * u64::from(fan);
            } else {
                form = 2;
                angles.droop = 0.7;
                angles.roll = 0.4;
                // A leaf from the ground without a stalk of its own starts as flat as others.
                if leaf.petiole.is_some() || !grounded {
                    angles.pitch = 0.6;
                }
                let twig = Space::grid(1, 3);
                let pinna = if rank > 1 {
                    twig + one * u64::from(2 * inner - 1)
                } else if part.stalk.is_some() {
                    twig + one
                } else {
                    one
                };
                let count = if leaf.ternate { 3 } else { 2 * pairs + 1 };
                space = Space::grid(5, 4) + pinna * u64::from(count);
            }
        }
        if leaf.petiole.is_some() {
            space += Space::grid(4, 4);
        }

        let colour = leaf.colour.as_deref().map(linear);
        let colour = colour.map(|c| c.lerp(linear(LEAF_STRAW), self.stage.fade));
        let stalk = leaf.stalk_colour.as_deref().map(linear);
        let record = Record::default()
            .real(or(leaf.petiole, 0.))
            .real(or(leaf.uneven, 0.))
            .real(or(leaf.stand, 0.9))
            .real(or(leaf.scatter, 0.5))
            .real(or(leaf.arch, 0.35))
            .real(or(leaf.girth, 0.0018))
            .colour(stalk.unwrap_or(self.stem))
            .int(form as u32)
            .real(leaf.len)
            .real(or(leaf.pitch, angles.pitch))
            .real(or(leaf.stir, angles.stir))
            .real(or(leaf.droop, angles.droop))
            .real(or(leaf.roll, angles.roll))
            .colour(colour.unwrap_or(self.leaf))
            .int(sheet)
            .real(or(leaf.sheet.w, 0.01))
            .int(leaflet)
            .int(fan)
            .int(pairs)
            .int(rank)
            .int(leaf.ternate)
            .real(or(leaf.start, 0.35))
            .real(or(leaf.angle, 1.1))
            .int(leaf.even)
            .real(or(leaf.branch, 0.45))
            .int(inner)
            .real(or(leaf.girth, 0.0016))
            .colour(stalk.unwrap_or(self.pale_stalk()))
            .real(or(leaf.stalk, 0.));
        assert_eq!(record.0.len(), 35);
        (self.append(record), space)
    }

    /// Packs leaves along a stem. Their places are multiplied by `climb`, but not their size.
    fn rank(&mut self, rank: &StemLeaves, climb: f64) -> (Vec<u32>, Space) {
        let (leaf, size) = self.leaf(&rank.leaf, ON_STEM, false);
        let [n, whorl] = [rank.n, rank.whorl.unwrap_or(1.)].map(whole);
        let [from, to] = rank.at.map_or([rank.from, rank.to], |at| [at; 2]);
        // The shader works out the size from the place.
        let above = |from: f64| (1. - from).max(0.01);
        let mut taper = rank.taper.unwrap_or(0.45);
        if climb != 1. {
            taper *= above(from * climb) / (climb * above(from));
        }
        let [from, to] = [from * climb, to * climb];
        let record = Record::default()
            .int(n)
            .int(whorl)
            .real(from)
            .real(to)
            .real(taper)
            .real(rank.twist.unwrap_or(0.))
            .real(rank.ranked.unwrap_or(0.))
            .real(rank.jitter.unwrap_or(0.))
            .int(leaf);
        (record.0, size * u64::from(n * whorl))
    }

    /// Packs the side branches and the head that they carry.
    fn branches(&mut self, arms: &Branches, top: &Head, top_record: u32) -> (u32, u32, Space) {
        let size = arms.size.unwrap_or(0.85);
        let leaves = whole(arms.leaves);
        let mut one = Space::grid(5, 5);
        let mut leaf = 0;
        if leaves > 0 {
            let last = self.plan.leaves.last().expect("a leaf for the branches");
            let space;
            (leaf, space) = self.leaf(&last.leaf, ON_STEM, false);
            one += space * u64::from(leaves + 1);
        }
        let (head, space) = match &self.plan.arm_head {
            Some(head) => self.head(head, size),
            None => (top_record, self.head_space(top, size)),
        };
        let n = whole(arms.n);
        let record = Record::default()
            .int(n)
            .real(arms.from)
            .real(arms.to)
            .real(arms.len)
            .real(arms.taper.unwrap_or(0.4))
            .real(arms.rise.unwrap_or(0.95))
            .int(arms.pair)
            .real(size)
            .int(leaves)
            .int(leaf);
        (self.append(record), head, (one + space) * u64::from(n))
    }

    // Flowers ----------------------------------------------------------------------------

    /// The lists of parts of an open and of a closed flower at this stage of the plant.
    fn stages<'b>(&self, flower: &'b Flower) -> [&'b [Part]; 2] {
        if self.stage.seed && flower.seed.is_empty() {
            [&flower.open; 2]
        } else if self.stage.seed {
            [&flower.seed; 2]
        } else {
            [&flower.open, &flower.closed]
        }
    }

    fn flower(&mut self, flower: &Flower) -> u32 {
        let lists = self.stages(flower);
        let mut record = Record::default().real(flower.r);
        for parts in lists {
            let at = self.parts(parts);
            let draws: u32 = parts.iter().map(random_numbers).sum();
            record = record.int(at).int(parts.len() as u32).int(draws);
        }
        self.append(record)
    }

    fn flower_space(&self, flower: &Flower) -> Space {
        let [open, closed] = self.stages(flower).map(|parts| Space {
            pieces: 1,
            vertices: parts.iter().map(part_vertices).sum(),
        });
        open.or(closed)
    }

    fn amount(&mut self, amount: Amount) -> u32 {
        let words = amount.terms().map(|x| (x as f32).to_bits());
        let end = self.words.len() as u32;
        let at = *self.amounts.entry(words).or_insert(end);
        if at == end {
            self.words.extend(words);
        }
        at
    }
    /// The amounts of a vector in the directions of a part, with 0 for those left out.
    fn vector(&mut self, vector: &[Amount]) -> [u32; 4] {
        assert!(vector.len() <= 4);
        std::array::from_fn(|i| self.amount(vector.get(i).copied().unwrap_or(Amount::Fixed(0.))))
    }

    fn parts(&mut self, parts: &[Part]) -> u32 {
        let records: Vec<_> = parts.iter().flat_map(|part| self.part(part).0).collect();
        assert_eq!(records.len(), PART * parts.len());
        self.append(Record(records))
    }

    fn part(&mut self, part: &Part) -> Record {
        let nothing = Amount::Fixed(0.);
        let grown = Amount::Fixed(1.);

        // Everything the part points to.
        let sheet = match (&part.sheet, &part.ribbon) {
            (Some(sheet), _) => self.sheet(sheet).0,
            (_, Some(ribbon)) => self.ribbon(ribbon).0,
            _ => 0,
        };
        let shade = self.shades(&part.shade);
        let children = if part.parts.is_empty() {
            0
        } else {
            let steady = part.parts.iter().all(|child| random_numbers(child) == 0);
            assert!(steady, "a part of a group has random numbers");
            self.parts(&part.parts)
        };
        let points: Vec<_> = part.points.iter().map(|point| self.vector(point)).collect();
        assert!(points.len() <= MOST_KNOTS as usize);
        let (list, length) = if part.kind == PartKind::Tube {
            let points = points.into_iter().flatten().collect();
            (self.append(Record(points)), part.points.len())
        } else {
            let profile = part.profile.iter().flatten().copied();
            let at = self.append(Record::default().reals(profile));
            (at, part.profile.len())
        };
        let at = self.vector(&part.at);
        let dir = self.vector(part.dir.as_deref().unwrap_or_default());
        let axis = self.vector(part.axis.as_deref().unwrap_or_default());
        let lift = self.amount(part.lift.unwrap_or(nothing));
        let len = self.amount(part.len.unwrap_or(grown));
        let w = self.amount(part.w.unwrap_or(nothing));
        let pitch = self.amount(part.pitch.unwrap_or(Amount::Fixed(0.5)));
        let droop = self.amount(part.droop.unwrap_or(Amount::Fixed(0.6)));
        let rise = self.amount(part.rise.unwrap_or(nothing));
        let arch = self.amount(part.arch.unwrap_or(nothing));

        // Random factors, as a smallest value and a range.
        let vary = |vary: Option<Vary>| match vary {
            None => [1., 0.],
            Some(Vary::Around(range)) => {
                let range = range * self.recipe.variation;
                [1. - 0.5 * range, range]
            }
            Some(Vary::Between([low, high])) => [low, high - low],
        };
        let [mix_low, mix_high] = part.colour.amount;
        let (spread, offset, span, flat) = match part.spread {
            Spread::Disc { offset, flat } => (0_u32, offset, 0., flat),
            Spread::Ball { offset, span, flat } => (1, offset, span, flat),
            Spread::Own => (2, 0., 0., 0.),
        };
        let (every, accent) = part
            .accent
            .as_ref()
            .map_or((0, DVec3::ZERO), |(n, tint)| (*n, self.mixed(tint)));
        let axis_kind = u32::from(part.axis.is_some()) + 2 * u32::from(part.upright);
        assert!(axis_kind < 3, "an upright part has no axis of its own");
        let end = self.mixed(part.end.as_ref().unwrap_or(&part.colour));

        let record = Record::default()
            .int(part.kind as u32)
            .int(whole(part.n))
            .int(part.frame as u32)
            .real(part.angle)
            .real(part.step)
            .int(spread)
            .reals([offset, span, flat])
            .int_all(at)
            .int(lift)
            .int(part.dir.is_some())
            .int_all(dir)
            .int(axis_kind)
            .int_all(axis)
            .int(len)
            .int(w)
            .int(pitch)
            .int(droop)
            .real(part.roll)
            .int(random_flags(part) | (u32::from(part.again) * 64))
            .reals(vary(part.vary_lift))
            .reals(vary(part.vary_len))
            .reals(vary(part.vary_tint))
            .real(part.stir.unwrap_or(0.))
            .real(part.chance.unwrap_or(1.))
            .int(sheet)
            .int(list)
            .int(length as u32)
            .reals(part.radii)
            .int(whole(part.sides.unwrap_or(8.)))
            .int(part_rows(part))
            .int(whole(part.panel.unwrap_or(1.)))
            .int(shade)
            .int(part.shade.len() as u32)
            .colour(self.colour(&part.colour))
            .colour(self.mixer(&part.colour))
            .reals([mix_low, mix_high - mix_low])
            .colour(end)
            .int(every)
            .colour(accent)
            .int(children)
            .int(part.parts.len() as u32)
            .int(rise)
            .int(arch)
            .int(part.colour.late)
            .int(part.cone);
        assert_eq!(record.0.len(), PART);
        record
    }

    // Flower heads -----------------------------------------------------------------------

    fn head(&mut self, head: &Head, size: f64) -> (u32, Space) {
        let or = |value: Option<f64>, usual: f64| value.unwrap_or(usual);
        let own = head.flower.as_ref().or(self.plan.flower.as_ref());
        let flower = self.flower(own.expect("a flower for the head"));
        let bracts = head.bracts.as_ref().map_or(0, |bracts| self.flower(bracts));
        let bract = head
            .bract
            .as_ref()
            .map_or(0, |leaf| self.leaf(leaf, ON_STEM, false).0);
        let radiate = head
            .radiate
            .map_or(0, |_| self.sheet(&radiate_sheet(head)).0);
        let stations = self.append(Record::default().reals(head.stations.iter().copied()));

        let stem_straw = linear(STEM_STRAW);
        let stalk = head.stalk.as_deref().map(linear);
        let stalk = stalk.map_or(self.stem, |c| c.lerp(stem_straw, self.stage.fade));
        // Usual values that differ between types.
        use HeadType as H;
        let kind = head.kind;
        let rise = match kind {
            H::Cyme => 0.8,
            H::Panicle => 0.7,
            _ => 0.3,
        };
        let rise = or(head.rise, rise);
        let record = Record::default()
            .int(kind as u32)
            .real(or(head.n, 1.))
            .int(whole(or(head.arms, 0.)))
            .real(or(head.len, 0.))
            .real(or(head.reach, 0.))
            .real(or(
                head.girth,
                match kind {
                    H::Corymb | H::Panicle => 0.0012,
                    _ => 0.0009,
                },
            ))
            .real(or(head.girth, 0.0011))
            .real(rise)
            .real(or(head.bud_rise, rise))
            .real(or(head.tilt, 0.3))
            .int(head.tilt.is_some())
            .real(or(head.from, if kind == H::Panicle { 0.7 } else { 0.6 }))
            .int(whole(or(head.whorl, 1.)))
            .int(head.even)
            .real(or(head.one_sided, 0.))
            .real(or(head.buds, if kind == H::Cap { 0. } else { 0.2 }))
            .real(or(
                head.closed,
                match kind {
                    H::Corymb => 0.06,
                    H::Cyme => 0.25,
                    _ => 0.12,
                },
            ))
            .real(or(head.taper, if kind == H::Panicle { 0.6 } else { 0.35 }))
            .real(or(head.shrink, 0.5))
            .real(or(head.nod, 0.))
            .real(or(head.face, if kind == H::Single { 0.3 } else { 0.35 }))
            .real(or(head.crook, 0.03))
            .real(or(head.lean, 0.45))
            .colour(head.colour.as_deref().map_or(stalk, linear))
            .colour(stalk)
            .real(or(head.stagger, 0.04))
            .real(or(head.depth, 0.08))
            .real(or(head.lift, if kind == H::Corymb { 0.5 } else { 0.8 }))
            .real(or(head.dome, 0.25))
            .real(or(head.cluster, 0.))
            .real(or(head.bulge, 0.22))
            .int(head.bulge.is_some())
            .real(or(head.low, 0.1))
            .real(or(head.pack, 0.7))
            .real(or(head.loose, 0.25))
            .real(or(head.sag, 0.))
            .real(or(head.up, 0.))
            .real(or(head.hub, 0.))
            .int(head.stalkless)
            .int(bracts)
            .int(bract)
            .real(or(head.open, 0.95))
            .real(or(head.flat, 0.7))
            .real(if self.stage.seed {
                0.
            } else {
                or(head.radiate, 0.)
            })
            .int(radiate)
            .real(or(head.stir, 0.))
            .real(or(head.fall, 0.))
            .real(or(head.bare, 0.35))
            .int(stations)
            .int(head.stations.len() as u32)
            .int(flower);
        assert_eq!(record.0.len(), 55);
        (self.append(record), self.head_space(head, size))
    }

    /// The most that a head can need. This follows the function for each type in
    /// `flora_plants_plan.wesl`.
    fn head_space(&self, head: &Head, size: f64) -> Space {
        let own = head.flower.as_ref().or(self.plan.flower.as_ref());
        let flower = own.map_or(Space::default(), |flower| self.flower_space(flower));
        let bracts = head
            .bracts
            .as_ref()
            .map_or(Space::default(), |bracts| self.flower_space(bracts));
        let n = head.n.unwrap_or(1.);
        let arms = head.arms.unwrap_or(0.);
        // The largest number of flowers when it varies by `range`.
        let up_to = |n: f64, range: f64| js_round(n * self.most(range)) as u64;

        let twig = Space::grid(1, 3);
        let arm = Space::grid(4, 4);
        let stalked = if head.nod.is_some() {
            Space::grid(8, 4)
        } else {
            Space::grid(3, 4)
        } + flower;
        let umbel = {
            let steps = if head.sag.is_some() { 4 } else { 2 };
            let stalk = if head.stalkless {
                Space::default()
            } else {
                Space::grid(steps, 3)
            };
            let range = if head.even { 0. } else { 0.25 };
            Space::grid(3, 6) + bracts + (stalk + flower) * up_to(n, range)
        };
        match head.kind {
            HeadType::Single => Space::grid(7, 5) + flower,
            HeadType::Umbel => umbel,
            HeadType::Raceme => {
                let bract = head.bract.as_ref();
                let bract = bract.map_or(Space::default(), |leaf| sheet_space(&leaf.sheet));
                (stalked + bract) * up_to(n * (0.5 + 0.5 * size), 0.15).max(2)
            }
            HeadType::Corymb => {
                (Space::grid(3, 4) + (twig + flower) * whole(n).into()) * whole(arms).into()
            }
            HeadType::Double => {
                let large = head
                    .radiate
                    .map_or(Space::default(), |_| sheet_space(&radiate_sheet(head)));
                let small = (twig + flower + large) * whole(n).into();
                bracts + (Space::grid(2, 3) + small) * up_to(arms * (0.45 + 0.55 * size), 0.).max(3)
            }
            HeadType::Cyme => stalked * up_to(n, 0.3).max(1),
            HeadType::Panicle => (arm + stalked * up_to(n, 0.).max(1)) * whole(arms).into(),
            HeadType::Cap => flower,
            HeadType::Crown => flower * 6,
            HeadType::Axils => (arm + umbel) * 5,
            HeadType::Froth => (arm + (twig + flower * 11) * 4) * 8,
            HeadType::Plume => Space::grid(4, 5) + (twig + flower * 11) * 20,
            HeadType::Pulpit => Space::grid(12, 24) + Space::grid(18, 14) + flower,
            HeadType::Runner => flower * head.stations.len() as u64,
        }
    }
}

impl Record {
    fn int_all(mut self, values: impl IntoIterator<Item = u32>) -> Self {
        self.0.extend(values);
        self
    }
}

/// The cleft petals around the edge of a compound umbel.
fn radiate_sheet(head: &Head) -> Sheet {
    Sheet {
        w: head.radiate_width.or(Some(0.42)),
        shape: Some(procgena_flora::plan::Shape::Heart),
        notch: Some(0.45),
        rows: Some(5.),
        cols: Some(4.),
        panel: Some(1.),
        ..Default::default()
    }
}

fn ribbon_grid(ribbon: &Ribbon) -> [u32; 2] {
    [ribbon.rows.unwrap_or(8.), ribbon.cols.unwrap_or(4.)].map(whole)
}
fn ribbon_space(ribbon: &Ribbon) -> Space {
    let [rows, cols] = ribbon_grid(ribbon);
    Space::grid(rows, cols)
}

fn sheet_space(sheet: &Sheet) -> Space {
    if let Some(points) = &sheet.outline {
        return Space::grid(
            whole(sheet.rings.unwrap_or(3.)),
            2 * points.len() as u32 - 2,
        );
    }
    let rows = sheet
        .lobes
        .map_or(sheet.rows.unwrap_or(7.), |lobes| 4. * lobes);
    let cols = if sheet.thick.is_some() {
        6.
    } else {
        sheet.cols.unwrap_or(2.)
    };
    Space::grid(whole(rows), whole(cols))
}

/// Pieces along a round part.
fn part_rows(part: &Part) -> u32 {
    match part.kind {
        PartKind::Lathe => part.profile.len().saturating_sub(1) as u32,
        _ => whole(part.rows.unwrap_or(1.)),
    }
}

fn part_vertices(part: &Part) -> u64 {
    let one = match part.kind {
        PartKind::Strip => sheet_space(part.sheet.as_deref().unwrap_or(&Sheet::default())).vertices,
        PartKind::Ribbon => part
            .ribbon
            .as_deref()
            .map_or(0, |ribbon| ribbon_space(ribbon).vertices),
        PartKind::Group => part.parts.iter().map(part_vertices).sum(),
        PartKind::Skip => 0,
        _ => Space::grid(part_rows(part), whole(part.sides.unwrap_or(8.))).vertices,
    };
    one * u64::from(whole(part.n))
}

/// What a part draws random numbers for: the `RANDOM_` bits of `flora_plan_data.wesl`.
fn random_flags(part: &Part) -> u32 {
    let mixes = part.colour.amount[0] != part.colour.amount[1];
    [
        part.chance.is_some(),
        part.vary_lift.is_some(),
        mixes,
        part.vary_len.is_some(),
        part.vary_tint.is_some(),
        part.stir.is_some(),
    ]
    .iter()
    .enumerate()
    .map(|(bit, &set)| u32::from(set) << bit)
    .sum()
}

/// How many new random numbers a part uses.
fn random_numbers(part: &Part) -> u32 {
    let copies = whole(part.n);
    match part.kind {
        PartKind::Skip => copies,
        _ if part.again => 0,
        _ => copies * random_flags(part).count_ones(),
    }
}
