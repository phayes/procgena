//! Plans: field plants described as data.
//!
//! A [`Plan`] says how a wildflower or another small plant is built: leaves at its base and
//! along its stems, a flower head, and the parts of one flower. `procgena_gpu` draws every
//! plan with the same shaders, so a new plant needs no code of its own.
//!
//! The plans are in `data/plans.json`, which `flora/tools/extract.mjs` writes.
//!
//! Lengths are in metres on a plant of the height in the species catalogue, and angles in
//! radians. Everything scales with the height of the recipe. A field that a plan leaves out
//! is `None`, and the shader's packing code in `procgena_gpu` fills in the usual value.
use crate::Recipe;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

static PLANS: LazyLock<BTreeMap<String, Plan>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/plans.json")).expect("embedded plans")
});

/// Plans that only apply on a day of the year.
static SEASONAL: LazyLock<BTreeMap<String, Plan>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/seasonal-plans.json"))
        .expect("embedded seasonal plans")
});

/// The plan of a species, or `None` for a species that is drawn another way.
///
/// This is the plan of a plant without a day of the year. [`Recipe::plan`] also knows the
/// others.
pub fn plan(species: &str) -> Option<&'static Plan> {
    PLANS.get(species)
}

impl Recipe {
    /// The plan that draws this plant, or `None` if it is drawn another way.
    ///
    /// On a recipe from [`Recipe::on_its_day`], this can be another plan than the usual one of
    /// the species: one with [`Plan::day`], which can also draw what is left of the plant in
    /// winter, its first leaves, and its seed heads.
    #[must_use]
    pub fn plan(&self) -> Option<&'static Plan> {
        let usual = plan(&self.species);
        let dated = (self.season.as_ref())
            .filter(|season| season.variant.is_none())
            .and_then(|season| Some((season, SEASONAL.get(&self.species)?)));
        match dated {
            // Plans of leaves and flowers alone can draw the days on which there is no more.
            Some((season, _)) if usual.is_some_and(|p| p.layout.is_none()) && season.fresh() => {
                usual
            }
            Some((_, dated)) => Some(dated),
            None => usual,
        }
    }
}

/// How much wider than its spread a picture of the whole plant must be to show all of it.
/// This is 1 for species without a plan.
pub fn reach(species: &str) -> f64 {
    plan(species).and_then(|plan| plan.girdle).unwrap_or(1.)
}

/// The species that have a plan, in alphabetical order.
pub fn planned_species() -> impl Iterator<Item = &'static str> {
    PLANS.keys().map(String::as_str)
}

/// How a small plant is built. See the [module](self) for units.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    /// How much wider than its catalogue spread the plant grows. Pictures of the whole
    /// plant need this much more room.
    pub girdle: Option<f64>,
    /// Whether the plant's texture has a picture of a leaf in place of plain leaf tissue.
    /// The leaves are then coloured from a plain strip below it.
    pub leaf_picture: bool,

    /// Number of stems.
    pub stems: Option<f64>,
    /// Length of the tallest stem, as a fraction of the plant's height.
    pub stature: Option<f64>,
    /// How much shorter the other stems may be, as a fraction.
    pub uneven: Option<f64>,
    /// Radius of a stem at its foot.
    pub girth: Option<f64>,
    /// Radius of a stem at its tip, as a fraction of `girth`.
    pub fine: Option<f64>,
    /// How far from the middle the stems leave the ground, as a fraction of the spread.
    pub root: Option<f64>,
    /// How far the stems lean out at the top, as a fraction of the spread.
    pub splay: Option<f64>,
    /// How far a stem may bow to one side, as a fraction of its length.
    pub bow: Option<f64>,
    /// How late the stems lean out. At 1 they are straight, and above it they rise first.
    pub curl: Option<f64>,
    /// How far a stem snakes from side to side, as a fraction of its length.
    pub wave: Option<f64>,
    /// The part of a stem that creeps along the ground, from 0 to 1.
    pub creep: Option<f64>,
    /// How strongly the stems arch over at the top.
    pub arch: Option<f64>,
    /// Number of pieces along a stem, and of sides around it.
    pub steps: Option<f64>,
    pub sides: Option<f64>,
    /// Every stem of this number has no flowers.
    pub sterile: Option<f64>,
    pub stem_colour: Option<String>,

    /// Leaves that grow from the ground.
    pub basal: Vec<Basal>,
    /// Leaves along the stems.
    pub leaves: Vec<StemLeaves>,
    /// Side branches, each with a flower head of its own.
    pub branches: Option<Branches>,
    /// The flower head of a stem.
    pub head: Option<Head>,
    /// The flower head of a side branch, where it differs from that of the stem.
    pub arm_head: Option<Head>,
    pub flower: Option<Flower>,

    /// Builds the plant in tiers. Then `basal`, `leaves`, `branches` and `head` aren't used,
    /// and lengths are fractions of the plant's height instead of metres.
    pub tiers: Option<Tiers>,
    /// Builds the plant with a layout that only its relatives share. Then the fields above
    /// aren't used, except `girdle` and `stems`, and lengths are fractions of the plant's
    /// height instead of metres.
    pub layout: Option<Layout>,
    /// How many times as many stems a plant in full flower has. 1.5 if left out.
    pub crowd: Option<f64>,
    /// How many times as many stems a sparse plant has. 0.5 if left out.
    pub thin: Option<f64>,
    /// Colours of a plant that has faded, if they aren't the usual ones.
    pub fading: Option<Fading>,
    /// The colour called `core`, which the calyx and the middle of flowers often have.
    pub core: Option<String>,
    /// The colour of the stems, if it follows from the plant's other colours. Takes the
    /// place of `stem_colour`.
    pub stem: Option<Tint>,
    /// Makes this a plan for the days of the year, and says which colours the plant then has.
    pub day: Option<DayColours>,
}

/// The colours of the flowers of a plant on a day of the year.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DayColours {
    /// While flowers are in bud. Petals have the colour of the leaves if this names none.
    pub bud: FlowerColours,
    /// While any flowers are open. Without a colour, those of the recipe and of
    /// [`Plan::core`] apply.
    pub open: FlowerColours,
    /// Once the flowers are over, while the plant still grows. What it leaves out has the
    /// colour of dead stems.
    pub seed: FlowerColours,
    /// The same on a plant that has died back.
    pub winter: FlowerColours,
    /// The colour of the middle of open flowers before any seed ripens. It turns into the one
    /// for open flowers with the seed.
    pub unripe: Option<String>,
    /// The colour that flower stems of a grass take on as they fall over.
    pub lodged: Option<String>,
}

/// The colour of petals, and the one of the middle of flowers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FlowerColours {
    pub petal: Option<Dye>,
    pub core: Option<Dye>,
}

/// A colour, as a code such as `#ffcc4a`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Dye {
    /// This colour.
    Full(String),
    /// The usual colour of the living plant, mixed with this one. The number is the share of
    /// this one, from 0 to 1.
    Mixed(String, f64),
}

/// How the colours of a plant change as its flowers fade.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fading {
    /// How far the `faded` variant is on the way to these colours, from 0 to 1.
    pub amount: f64,
    /// The same for the variants `ripe` and `dry` of a crop. 0.8 if left out.
    pub ripe: Option<f64>,
    pub dry: Option<f64>,
    /// How far petals are on that way, as a fraction of what it is for the leaves. 1 if left
    /// out.
    pub petal_share: Option<f64>,
    pub leaf: String,
    pub petal: String,
    pub core: String,
    /// The colour that petals take on in the variants `ripe` and `dry`, if it isn't `petal`.
    pub dry_petal: Option<String>,
    /// The colour of the stems in the variant `dry`, if it isn't [`Plan::stem`].
    pub dry_stem: Option<Tint>,
}

/// A way to build a plant that only a few species share, with a shader of its own in
/// `procgena_gpu`: `flora_plan_<kind>.wesl`. That shader says what the numbers, the colours and
/// the blades are for. All plans of one kind have the same names.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Layout {
    pub kind: String,
    /// Amounts, and 0 or 1 for things that a species has or lacks.
    pub numbers: BTreeMap<String, f64>,
    /// Shapes of leaves and petals.
    pub blades: BTreeMap<String, Ribbon>,
    /// Colours besides those of the recipe, as codes such as `#ffcc4a`.
    pub colours: BTreeMap<String, String>,
    /// Lists of numbers that belong together, such as those that describe a leaf.
    pub tables: BTreeMap<String, Vec<f64>>,
    /// How far a windswept plant leans at its tips, as a fraction of its spread.
    pub drift: f64,
    pub space: LayoutSpace,
    /// The shader draws the plant at any size, and it is then scaled to the height and spread of
    /// the recipe. [`Plan::stems`] is the number of leaves and stalks that bend on their own,
    /// whatever the density.
    pub measured: bool,
    /// The shader draws the plant with the spread of its species, and it is then widened to the
    /// spread of the recipe and leaned. [`drift`](Self::drift) is a slope for these plants,
    /// whatever their spread.
    pub stretched: bool,
    /// Height of the `young` variant of a [`stretched`](Self::stretched) plant, as a fraction of
    /// the height of the others. 1 if left out.
    pub young: Option<f64>,
    /// Lengths are in metres on a plant with the height of its species, instead of fractions of
    /// the height.
    pub metres: bool,
    /// The plant is a cactus. Its texture holds the skin of its stems, which repeats along them,
    /// and its table `coat` says how many ribs and spines that skin has. Only for a `measured`
    /// layout.
    pub cactus: bool,
    /// Makes the plant a tufted grass.
    pub tuft: Option<Tuft>,
}

/// A grass whose leaves grow from the ground, apart from the stems with its flower heads.
/// [`Plan::stems`] is then the number of leaves, and [`LayoutSpace`] has the space for each.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tuft {
    /// Number of flower heads.
    pub heads: f64,
    /// How many times as many leaves, and flower heads, the `lush` variant has.
    pub lush: [f64; 2],
    /// How many times as many flower heads the `seeded` variant has.
    pub seeded: f64,
    /// Rounds both numbers to the nearest whole number, instead of up.
    pub rounded: bool,
    /// Height of the `short` variant, as a fraction of the height of the others.
    pub short: f64,
    /// The most surfaces and vertices for each flower head with its stem.
    pub pieces: u64,
    pub vertices: u64,
    pub shoots: LeafyShoots,
}

/// Upright stems with leaves, which some grasses have instead of a tuft, or besides it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LeafyShoots {
    pub count: f64,
    /// How many times as many the `lush` variant has.
    pub lush: f64,
    /// The most surfaces and vertices for each.
    pub pieces: u64,
    pub vertices: u64,
}

/// The most that a plant can consist of: surfaces, and vertices to draw them. Each pair is
/// first for the whole plant, whatever its number of stems, and then for each of its stems.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutSpace {
    pub pieces: [u64; 2],
    pub vertices: [u64; 2],
}

/// Upright square stems with leaves in opposite pairs, and tiers of flowers above them, as in
/// the mint family.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Tiers {
    /// Number of tiers, and the radius of the flowers in the lowest.
    pub n: f64,
    pub size: f64,
    /// Length of the stems. [`Plan::stature`] says where on them the lowest tier is.
    pub height: f64,
    /// Number of leaf pairs below the tiers.
    pub pairs: f64,
    /// Extra distance between the two lowest tiers, in steps from one tier to the next.
    pub gap: f64,
    /// Where the stems leave the ground, and how far they lean out from there, as fractions
    /// of the spread.
    pub foot: f64,
    pub reach: f64,
    /// Whether the stem has the `core` colour between the tiers.
    pub dark: bool,

    /// The leaves on the stems, and how many tiers have a pair too, from the lowest.
    pub leaf: TierLeaf,
    pub leafy: f64,
    /// Eight leaves around the foot of each stem.
    pub rosette: Option<TierLeaf>,
    /// Joins the stems by runners over the ground, with a leaf on each.
    pub runners: bool,
    /// Which stems have a pair of side shoots with flowers.
    pub shoots: Shoots,

    /// Parts in the middle of every tier, such as bracts, as a flower of the same radius.
    pub collar: Vec<Part>,
    /// Number of flowers on each side of a tier. At 0 there is one, on a short stalk.
    pub side: f64,
    /// Which way flowers on a stalk look.
    pub facing: Facing,
    /// How likely a flower is to be closed: in the top tier, and in the others.
    pub closed: [f64; 2],
    /// How far the mouth of a flower is above its foot: the least, and by how much more it
    /// can be. The flower's parts get it as `p`, see [`Spread::Own`].
    pub lift: [f64; 2],
}

/// A leaf of a plant that grows in [`Tiers`].
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TierLeaf {
    pub len: f64,
    /// Half the width.
    pub width: f64,
    /// Length of the stalk, as a fraction of `len`, and how far it rises on the way.
    pub petiole: f64,
    pub stand: f64,
    /// How far the middle of the leaf bends up, as a fraction of `len`.
    pub arch: f64,
    /// Size on a stem, and how much smaller leaves at the top are.
    pub scale: f64,
    pub taper: f64,
    /// How bright the leaf is, and how much of the `core` colour it has.
    pub gain: f64,
    pub core: f64,
    pub blade: Ribbon,
}

/// Which stems of a plant in [`Tiers`] have side shoots.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Shoots {
    #[default]
    None,
    /// The first stem only.
    First,
    /// Every second stem.
    Half,
    All,
}

/// Which way the two flowers of a tier look, if each is on a stalk of its own.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Facing {
    /// Both to the same side of the stem, at right angles to the leaves.
    #[default]
    Across,
    /// The same way as those of all other tiers.
    Together,
}

/// A petal or leaf along an arched midrib. Its ends are given instead of angles: it reaches
/// `len` outwards while it rises by `rise`, and its middle is `arch` higher than that.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Ribbon {
    /// How pointed the ends are: above 1 they are drawn out, and below 1 they are blunt. 0.72
    /// if left out.
    pub shape: Option<f64>,
    /// Moves the widest part towards the tip, or towards the foot if negative.
    pub flare: Option<f64>,
    /// How far the edges fold up, as a fraction of the width. 0.18 if left out.
    pub fold: Option<f64>,
    /// How strongly the surface ripples.
    pub ripple: Option<f64>,
    /// How deep the teeth are, one for every two `rows`.
    pub serration: Option<f64>,
    /// The number of teeth of a saw-like edge. Takes the place of `serration`.
    pub teeth: Option<f64>,
    /// How far the middle of the tip is cut back, as a fraction of the length.
    pub notch: Option<f64>,
    /// Pieces along and across. 8 and 4 if left out.
    pub rows: Option<f64>,
    pub cols: Option<f64>,
    /// Which plain material covers it. See [`Sheet::panel`].
    pub panel: Option<f64>,
    /// The colour at the tip.
    pub tip: Option<Tint>,
    /// The colour of a narrow rim.
    pub margin: Option<Tint>,
}

/// A rosette of leaves at the foot of the plant.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Basal {
    pub n: f64,
    /// Number of separate rosettes to share the leaves between.
    pub crowns: Option<f64>,
    /// How much lower the outer leaves lie than the inner ones.
    pub fan: Option<f64>,
    /// How far from the middle of a rosette the outer leaves start.
    pub ring: Option<f64>,
    /// How far above the ground the leaves start.
    pub lift: Option<f64>,
    pub leaf: Leaf,
}

/// Leaves spaced along a stem.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct StemLeaves {
    pub n: f64,
    /// Where the lowest and highest leaves are, from 0 at the foot of the stem to 1 at the
    /// tip.
    pub from: f64,
    pub to: f64,
    /// The place of all the leaves, for a single tier. Takes the place of `from` and `to`.
    pub at: Option<f64>,
    /// Number of leaves at each place.
    pub whorl: Option<f64>,
    /// How much smaller the highest leaves are.
    pub taper: Option<f64>,
    /// Extra turn around the stem from one leaf to the next.
    pub twist: Option<f64>,
    /// Puts the leaves in two rows, at this angle to either side of the way the stem leans.
    pub ranked: Option<f64>,
    /// How far leaves may slip down the stem, as a fraction.
    pub jitter: Option<f64>,
    pub leaf: Leaf,
}

/// Side branches of a stem.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Branches {
    pub n: f64,
    pub from: f64,
    pub to: f64,
    pub len: f64,
    pub taper: Option<f64>,
    /// The angle to the ground.
    pub rise: Option<f64>,
    /// Whether the branches grow in opposite pairs.
    pub pair: bool,
    /// Size of the flower head compared with that of the stem.
    pub size: Option<f64>,
    /// Number of small leaves on each branch, which then has one at its foot too.
    pub leaves: f64,
}

/// One leaf: a flat [`Sheet`], or several on a shared stalk.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Leaf {
    /// Length of the stalk that carries the leaf.
    pub petiole: Option<f64>,
    /// How much the length of that stalk varies.
    pub uneven: Option<f64>,
    /// The angle of the stalk to the ground, and how much it varies.
    pub stand: Option<f64>,
    pub scatter: Option<f64>,
    /// How much the stalk bends over.
    pub arch: Option<f64>,
    /// Radius of the stalk or, without one, of the midrib that carries the leaflets.
    pub girth: Option<f64>,
    pub stalk_colour: Option<String>,

    /// Length of the leaf without its stalk.
    pub len: f64,
    /// The angle of the leaf to the ground where it starts, and how much it varies.
    pub pitch: Option<f64>,
    pub stir: Option<f64>,
    /// How far the leaf bends down by its tip.
    pub droop: Option<f64>,
    /// How far the leaf may be tilted to one side.
    pub roll: Option<f64>,
    pub colour: Option<String>,
    /// Gap between the end of a compound leaf's midrib and this leaflet.
    pub stalk: Option<f64>,
    #[serde(flatten)]
    pub sheet: Sheet,

    /// Spreads this number of leaflets from one point.
    pub fan: Option<f64>,
    /// The leaflets of a compound leaf.
    pub leaflet: Option<Box<Leaf>>,
    /// Pairs of leaflets along the midrib.
    pub pairs: Option<f64>,
    /// With 2, each leaflet is itself divided into smaller ones.
    pub rank: Option<f64>,
    /// Puts three leaflets at the end of the midrib instead of pairs along it.
    pub ternate: bool,
    /// Where the lowest pair is, as a fraction of the length.
    pub start: Option<f64>,
    /// The angle between the midrib and the leaflets.
    pub angle: Option<f64>,
    /// Gives all pairs the same size.
    pub even: bool,
    /// Length of a divided leaflet, as a fraction of the length of the leaf.
    pub branch: Option<f64>,
    /// Number of steps along a divided leaflet. Each has two small leaflets, and the last
    /// has one.
    pub inner: Option<f64>,
}

/// The shape of a flat leaf or petal.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Sheet {
    /// Half the width at the widest point.
    pub w: Option<f64>,
    /// How the width changes from the foot to the tip.
    pub shape: Option<Shape>,
    /// Number of pieces along the sheet and across it.
    pub rows: Option<f64>,
    pub cols: Option<f64>,
    /// How much the edges rise above the midrib.
    pub fold: Option<f64>,
    /// Number of lobes along each edge, how deep the gaps between them are and how far they
    /// point forwards.
    pub lobes: Option<f64>,
    pub depth: Option<f64>,
    pub sweep: Option<f64>,
    /// Depth of the teeth along the edge.
    pub teeth: Option<f64>,
    /// Which plain material of the plant's texture covers the sheet: 0 for leaves, 1 for
    /// petals, 2 for petals with markings and 3 for pollen and seeds.
    pub panel: Option<f64>,
    pub ripple: Option<f64>,
    /// The colour that the tip of a thick leaf fades to.
    pub edge: Option<String>,
    /// Makes the leaf fleshy with a keel below, this many times as thick as it is wide.
    pub thick: Option<f64>,
    /// Depth of the notch in the tip.
    pub notch: Option<f64>,
    /// Depth of the cuts in the tip.
    pub fringe: Option<f64>,

    /// Draws the sheet from its outline instead: points `[across, along]` for one half of it,
    /// from the notch at the stalk to the tip. A third number from 0 to 1 says how close the
    /// point is to a main vein. Every point must be visible from the stalk.
    pub outline: Option<Vec<Vec<f64>>>,
    /// Number of pieces from the stalk to the outline.
    pub rings: Option<f64>,
    /// How much the edges curl up.
    pub cup: Option<f64>,
    /// How much paler the main veins are.
    pub nerve: Option<f64>,
    /// Whether the main veins spread from the stalk like fingers.
    pub palmate: bool,
    /// Stretches the outline sideways.
    pub width: Option<f64>,
    /// Height of waves along the edge.
    pub wave: Option<f64>,

    /// Markings, painted one over the other.
    pub shade: Vec<Shade>,
}

/// How the width of a [`Sheet`] changes from its foot to its tip.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Shape {
    Lance,
    Oval,
    Strap,
    Linear,
    Spoon,
    Wedge,
    Fan,
    Heart,
    Round,
    Obovate,
    Tepal,
    Ray,
}

/// One marking on a leaf, petal or tube.
///
/// `t` runs from 0 at the foot to 1 at the tip, and `x` from -1 at one edge to 1 at the
/// other. Around a tube, `x` runs from 0 to 1.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Shade {
    /// The colour of the marking. Without one, the marking multiplies the brightness by
    /// `strength` instead of mixing in a colour.
    pub colour: Option<Tint>,
    /// How much of the colour to mix in, as `[a, b, c, d]` for `a + b t + c |x| + d t²`. All
    /// of it if left out. For a colour, the result is kept between 0 and 1. It is then
    /// multiplied by `strength`.
    pub ramp: Option<[f64; 4]>,
    pub strength: Option<f64>,
    /// Limits the marking to the values of `t` between these two.
    pub t: Option<[f64; 2]>,
    /// Limits the marking to the values of `|x|` between these two.
    pub x: Option<[f64; 2]>,
    /// Limits the marking to places where the pattern is dark.
    pub pattern: Option<Pattern>,
    /// Numbers that the pattern uses. See [`Pattern`].
    pub scale: Vec<f64>,
}

/// Where a [`Shade`] applies. `a`, `b`, `c` and `d` are its `scale` numbers.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Pattern {
    /// `a` lines from foot to tip, for each half of the sheet.
    Pencil = 1,
    /// Every column of the mesh whose number divided by `a` leaves `b`.
    Columns,
    /// Changes the strength by up to `c`, in waves of `sin(a t + b x)`.
    Waves,
    /// Spots where `sin(a t + b x) cos(c x + d t)` is above 0.34.
    Spots,
    /// Dashes where `sin(a t + b x)` is above 0.1, except near the lines where `sin(c x)` is 0.
    Dashes,
    /// Soft irregular patches, `a` of them along the sheet for every 26.
    Mottle,
    /// Thin veins that fan out from the stalk of a sheet with an outline: where the sine of
    /// `a` times the angle is below `b (c - t) + d`.
    Fan,
    /// Adds `strength` times how far `|x|` or `1.05 t` is above `a`, in units of `b`, to `c`.
    Rim,
    /// An oval patch around `t = a`, with the radii `b` along the sheet and `c` across it.
    Oval,
    /// Left half only.
    Half,
    /// A V whose tip is at `t = a`. Its arms fall by `b` at the edges, and it is `c` wide.
    Chevron,
    /// A band at the foot that ends at `t = a`, and at `a - b` along the edges.
    Blotch,
    /// Like `t`, but the end of the band waves by `a cos(b x)`.
    Scallop,
}

/// Which way the flowers of a [`Head`] are arranged.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum HeadType {
    /// One flower at the tip.
    #[default]
    Single,
    /// Stalks that spread from one point.
    Umbel,
    /// Flowers on short stalks along the stem.
    Raceme,
    /// Stalks of different lengths that all reach the same flat or domed top.
    Corymb,
    /// An umbel whose stalks each carry a smaller umbel.
    Double,
    /// A few forking stalks near the tip.
    Cyme,
    /// Side arms, each with several flowers.
    Panicle,
    /// One flower that continues the stem, without a stalk.
    Cap,
    /// Upright flowers at the tip and among the top leaves.
    Crown,
    /// Drooping umbels on stalks along the top of the stem.
    Axils,
    /// Arms of different lengths with dense round clusters of tiny flowers.
    Froth,
    /// A cone of short twigs that carries on the line of an arching stem.
    Plume,
    /// A striped tube with a hood, around a club.
    Pulpit,
    /// Flowers standing at places along a creeping stem.
    Runner,
}

/// The flower head of a stem or side branch. Each type uses only some of the fields.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Head {
    #[serde(rename = "type")]
    pub kind: HeadType,
    /// Number of flowers. For `corymb`, `double` and `panicle`, those of one arm.
    pub n: Option<f64>,
    /// Number of arms.
    pub arms: Option<f64>,
    /// Length of the flower stalks.
    pub len: Option<f64>,
    /// Length of the arms, or of the stalks of an umbel.
    pub reach: Option<f64>,
    /// Radius of the flower stalks or arms.
    pub girth: Option<f64>,
    /// The angle of the flower stalks or arms to the ground.
    pub rise: Option<f64>,
    /// The angle of the stalks of buds.
    pub bud_rise: Option<f64>,
    /// The angle of the flowers to the ground, if they don't follow their stalks.
    pub tilt: Option<f64>,
    /// Where on the stem the lowest flower or arm is, from 0 to 1.
    pub from: Option<f64>,
    /// Number of flowers at each place on the stem.
    pub whorl: Option<f64>,
    /// Spaces the flowers evenly, instead of closer together at the bottom. For `umbel`,
    /// gives every umbel the same number of flowers.
    pub even: bool,
    /// Keeps the flowers within this angle of the way the stem leans.
    pub one_sided: Option<f64>,
    /// The part of the flowers, from the top, that are still buds.
    pub buds: Option<f64>,
    /// The part of the flowers that are closed, at random.
    pub closed: Option<f64>,
    /// How much smaller the flowers, or shorter the arms, are at the top.
    pub taper: Option<f64>,
    /// How much shorter the stalks are at the top.
    pub shrink: Option<f64>,
    /// How far the flowers hang down, from 0 to 1.
    pub nod: Option<f64>,
    /// How far hanging flowers look outwards.
    pub face: Option<f64>,
    /// Size of the bend above a hanging `single` flower.
    pub crook: Option<f64>,
    /// How far a `single` flower leans outwards.
    pub lean: Option<f64>,
    /// Colour of the bend above a hanging `single` flower.
    pub colour: Option<String>,
    /// Colour of the stalks and arms.
    pub stalk: Option<String>,
    /// How far apart down the stem the stalks of a `cyme` start.
    pub stagger: Option<f64>,
    /// How far down the stem the arms of a `corymb` start.
    pub depth: Option<f64>,
    /// How high the arms of a `corymb` reach, or the angle of the flower stalks on the arms
    /// of a `panicle`.
    pub lift: Option<f64>,
    /// How much lower the outer arms of a `corymb` end.
    pub dome: Option<f64>,
    /// Size of the cluster of flowers on each arm.
    pub cluster: Option<f64>,
    /// How round that cluster is on top.
    pub bulge: Option<f64>,
    /// How far down the lowest stalks of an umbel point, how evenly they fill it and how much
    /// their length varies.
    pub low: Option<f64>,
    pub pack: Option<f64>,
    pub loose: Option<f64>,
    /// How far stalks or arms sag under the weight of their flowers.
    pub sag: Option<f64>,
    /// Turns the flowers of an umbel up.
    pub up: Option<f64>,
    /// Radius of the knob in the middle of an umbel.
    pub hub: Option<f64>,
    /// Leaves out the stalks of an umbel.
    pub stalkless: bool,
    /// Narrow leaves around the foot of an umbel.
    pub bracts: Option<Flower>,
    /// A leaf below each flower of a `raceme`.
    pub bract: Option<Leaf>,
    /// How far the outer stalks of a `double` umbel lean out, and how flat its top is.
    pub open: Option<f64>,
    pub flat: Option<f64>,
    /// Length of the large outer petals of a `double` umbel, and their width as a fraction of
    /// that.
    pub radiate: Option<f64>,
    pub radiate_width: Option<f64>,
    /// How unevenly the arms of a `panicle` are spaced.
    pub stir: Option<f64>,
    /// How far the arms of a `panicle` bend over.
    pub fall: Option<f64>,
    /// The part of each arm of a `panicle` without flowers.
    pub bare: Option<f64>,
    /// The places on the stem of the flowers of a `runner`.
    pub stations: Vec<f64>,
    /// The flower of this head, if it differs from the plant's.
    pub flower: Option<Flower>,
}

/// One flower, as a list of parts for each stage it can be in.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Flower {
    /// Radius of an open flower. All lengths and widths in its parts are fractions of this.
    pub r: f64,
    pub open: Vec<Part>,
    pub closed: Vec<Part>,
    /// The seed head. If this is empty, the plant keeps `open` when it has seeds, as bracts do.
    pub seed: Vec<Part>,
}

/// What a [`Part`] of a flower draws.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum PartKind {
    /// A flat petal or leaf.
    Strip,
    /// A smooth body with a round cross-section, given by its `profile`.
    Lathe,
    /// An egg shape.
    Ball,
    /// A stalk through `points`.
    Tube,
    /// Other parts, drawn as if this were a flower.
    Group,
    /// Nothing. Passes over `n` random numbers, so that the flowers which follow keep the
    /// same shape as in ProcThreeTree.
    Skip,
    /// A petal or bract with the shape of a [`Ribbon`].
    Ribbon,
    /// A dark-footed ball for calyces, spikes and anthers.
    Bead,
}

/// A number that can differ from one copy of a [`Part`] to the next.
///
/// Four numbers `[a, b, c, d]` stand for `a + b p + c q + d s`, where `p`, `q` and `s`
/// depend on the copy. See [`Spread`].
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Amount {
    Fixed(f64),
    Varying([f64; 4]),
}

impl Amount {
    /// The four numbers `[a, b, c, d]`.
    pub fn terms(self) -> [f64; 4] {
        match self {
            Self::Fixed(a) => [a, 0., 0., 0.],
            Self::Varying(terms) => terms,
        }
    }
}

/// A random factor.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Vary {
    /// Up to half of this below or above 1. The recipe's `variation` scales it.
    Around(f64),
    /// Between two values, whatever the recipe's `variation` is.
    Between([f64; 2]),
}

/// How the numbers `p`, `q` and `s` of an [`Amount`] follow from the copy. With `u` for
/// `(copy + offset) / n`:
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Spread {
    /// Fills a disc: `p` is `u`, `q` is `sqrt(u)` and `s` is `sqrt(1 - flat u)`.
    Disc { offset: f64, flat: f64 },
    /// Covers a ball from the top: `p` is `1 - span u`, `q` is `sqrt(1 - flat p²)` and `s` is
    /// `p`, or 0 below the middle.
    Ball { offset: f64, span: f64, flat: f64 },
    /// `p` is a number that the plant gives to the whole flower, such as [`Tiers::lift`].
    /// `q` and `s` are 0.
    Own,
}

/// The directions that `at`, `points`, `dir` and `axis` of a [`Part`] use.
///
/// The first one points outwards at the angle of the copy, the second is a quarter turn
/// further around the flower's axis, and the third is that axis. Lists with a fourth number
/// add the direction straight up from the ground.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum Frame {
    /// Angle 0 is the way the whole flower is turned.
    #[default]
    Spun,
    /// Angle 0 is the same for all flowers that face the same way.
    Around,
    /// Angle 0 is the top of a flower that looks sideways.
    Face,
    /// Angle 0 is the top of the flower, seen from a slant.
    Slanted,
    /// Like `spun`, but level with the ground whichever way the flower looks.
    Level,
    /// For parts of a group: the direction in which this copy of the group points outwards.
    Outer,
}

/// One or more copies of a shape around the middle of a flower.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Part {
    pub kind: PartKind,
    /// Number of copies.
    #[serde(default = "one")]
    pub n: f64,
    #[serde(default)]
    pub frame: Frame,
    /// Angle of the first copy, and from each copy to the next.
    #[serde(default)]
    pub angle: f64,
    #[serde(default)]
    pub step: f64,
    #[serde(default = "Spread::disc")]
    pub spread: Spread,
    /// Where the part starts.
    #[serde(default)]
    pub at: Vec<Amount>,
    /// Extra distance along the axis for the whole part or, for a `tube`, for its tip.
    pub lift: Option<Amount>,
    pub vary_lift: Option<Vary>,
    /// The direction a `strip` grows in. Outwards if left out.
    pub dir: Option<Vec<Amount>>,
    /// The axis of the part, or the upper side of a `strip`. The flower's axis if left out.
    pub axis: Option<Vec<Amount>>,
    /// Gives a `strip` an upper side that faces the sky.
    #[serde(default)]
    pub upright: bool,

    /// Length of a `strip` or `ribbon`, or half the length of a `ball` or `bead`.
    pub len: Option<Amount>,
    pub vary_len: Option<Vary>,
    /// Radius of a `ball` or `bead`, or half the width of a `ribbon`. For a `strip`, half its
    /// width in metres on flowers of every size, in place of the width of its sheet.
    pub w: Option<Amount>,
    /// The shape of a `ribbon`, how far its tip is above its foot, and how much higher its
    /// middle is than halfway between them.
    pub ribbon: Option<Box<Ribbon>>,
    pub rise: Option<Amount>,
    pub arch: Option<Amount>,
    /// Gives a `bead` the knobbly, tapering shape of a cone.
    #[serde(default)]
    pub cone: bool,
    /// The angle of a `strip` to the disc of the flower where it starts: 1.57 follows the
    /// axis.
    pub pitch: Option<Amount>,
    /// Random change of `pitch`, up to half of this either way.
    pub stir: Option<f64>,
    /// How far a `strip` bends away from the axis by its tip.
    pub droop: Option<Amount>,
    #[serde(default)]
    pub roll: f64,
    /// The shape of a `strip`. Its width is a fraction of the flower's radius.
    pub sheet: Option<Box<Sheet>>,

    /// The outline of a `lathe`: `[distance along the axis, radius]`.
    #[serde(default)]
    pub profile: Vec<[f64; 2]>,
    /// The middle line of a `tube`, from `at`.
    #[serde(default)]
    pub points: Vec<Vec<Amount>>,
    /// Radius of a `tube` at its foot and its tip.
    #[serde(default)]
    pub radii: [f64; 2],
    /// Number of sides of a `lathe`, `ball` or `tube`, and of pieces along it.
    pub sides: Option<f64>,
    pub rows: Option<f64>,
    /// Which plain material covers a `lathe` or `ball`. See [`Sheet::panel`].
    pub panel: Option<f64>,
    /// Markings of a `lathe`.
    #[serde(default)]
    pub shade: Vec<Shade>,

    pub colour: Tint,
    /// The colour at the tip of a `tube`.
    pub end: Option<Tint>,
    pub vary_tint: Option<Vary>,
    /// Another colour for every copy whose number this divides: `[number, colour]`.
    pub accent: Option<(u32, Tint)>,

    /// How likely each copy is, from 0 to 1.
    pub chance: Option<f64>,
    /// Uses the same random numbers as the part before it.
    #[serde(default)]
    pub again: bool,
    /// The parts of a `group`. These can't be groups themselves.
    #[serde(default)]
    pub parts: Vec<Part>,
}

fn one() -> f64 {
    1.
}

impl Spread {
    fn disc() -> Self {
        Self::Disc {
            offset: 0.,
            flat: 0.,
        }
    }
}

/// The colour of a [`Part`].
#[derive(Clone, Debug, Deserialize)]
#[serde(from = "TintData")]
pub struct Tint {
    /// A colour such as `#ffcc4a`, or the name of a colour of the plant: `petal`, `leaf`,
    /// `stem`, `core` or `bud`. `young` is `leaf` on a plant in bud, and `petal` on others.
    pub of: String,
    /// Whether the colour turns to straw when the flower fades. The plant's own colours always
    /// do.
    pub fades: bool,
    /// A second colour to mix in, or the name of one.
    pub mix: Option<String>,
    /// How much of `mix`: at least the first number, and up to the second at random. The two
    /// are the same for a fixed amount, which uses no random number.
    pub amount: [f64; 2],
    /// Multiplies the brightness of the first colour.
    pub gain: f64,
    /// Mixes in the second colour after the random brightness of the part, which then
    /// changes the first one only.
    pub late: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TintData {
    Name(String),
    Full(TintFields),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TintFields {
    of: String,
    #[serde(default)]
    fades: bool,
    mix: Option<String>,
    #[serde(default)]
    amount: [f64; 2],
    #[serde(default = "one")]
    gain: f64,
    #[serde(default)]
    late: bool,
}

impl From<TintData> for Tint {
    fn from(data: TintData) -> Self {
        let fields = match data {
            TintData::Name(of) => TintFields {
                of,
                fades: false,
                mix: None,
                amount: [0.; 2],
                gain: 1.,
                late: false,
            },
            TintData::Full(fields) => fields,
        };
        Self {
            of: fields.of,
            fades: fields.fades,
            mix: fields.mix,
            amount: fields.amount,
            gain: fields.gain,
            late: fields.late,
        }
    }
}
