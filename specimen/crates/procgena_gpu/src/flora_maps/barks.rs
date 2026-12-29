//! The bark of each species: how it cracks and peels, and how it is coloured.
//!
//! A species has a treatment of its own only on its own kind of bark. With another kind, set in
//! a recipe, it looks like every other plant with that kind.
use crate::mulberry::Rng;
use procgena_flora::Recipe;
use std::f64::consts::TAU;

/// How the bark cracks and peels. The constants in `flora_bark_forms.wesl` have the same order,
/// and the function there for each shape says which numbers and colours it reads.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Shape {
    /// Only what the coat paints.
    #[default]
    Bare,
    Fractured,
    Warty,
    Corky,
    Hickory,
    Tiled,
    Fluted,
    Striped,
    Polished,
    Banded,
    Plated,
    FineGrained,
    Birch,
    Aspen,
    StringyFurrows,
    Nodules,
    FlakingScales,
    Larch,
    Blocks,
    Horizontal,
    Strips,
    Fibrous,
    Scaly,
    Cherry,
    Lenticels,
    Poplar,
    Terraces,
    Shed,
    Sheets,
    Flakes,
    Cane,
    RootMat,
    LeafBases,
    LeafRings,
    Folds,
    Hammered,
    OchreFlakes,
    LeafSheaths,
    Yew,
    FibreRidges,
    FrondScars,
    FrondFibres,
}

/// How the bark is coloured. The constants in `flora_bark.wesl` have the same order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Coat {
    /// Dark cracks, warm inner bark and grey weathered faces.
    Weathered,
    /// The smooth skin of gums that shed their bark.
    Skin,
    Paper,
    Rainbow,
    Ringed,
    Plain,
}

/// Details of a few species. Each is a bit, defined in the shader that reads it.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Trait {
    /// Branch sockets have closed into slits with tapered ends.
    Eyes = 1,
    /// New skin has grown over the branch sockets.
    Healed = 2,
    /// Thorns have broad bases with dark tips.
    Spines = 4,
    /// Fine horizontal lines wrap the trunk.
    Girdled = 8,
    /// Plates are dark along their edges.
    Edged = 16,
    /// Bleached outer plates split to show rusty inner bark.
    Bleached = 32,
    /// Bark hangs in long shreds.
    Shredded = 64,
    /// Small rusty specks.
    Rusty = 128,
    /// A bloom of pale powder.
    Powdered = 256,
    /// The coloured twigs of willows.
    Twiggy = 512,
}

/// The shape and colouring of one plant's bark. `BarkForm` in `flora_paint_common.wesl` says
/// what each value does.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Bark {
    shape: Shape,
    coat: Coat,
    traits: u32,
    displaces: bool,
    tint: [f32; 3],
    fibre: f32,
    inner_tint: [f32; 3],
    thread: f32,
    ash: f32,
    wear: f32,
    warm: f32,
    cool: f32,
    face: [f32; 2],
    thorns: u32,
    sockets: bool,
    pores: [f32; 3],
    numbers: [f32; 20],
    tones: [[f32; 3]; 3],
    /// Size and depth of the grooves, for `groove_scale` and `groove_depth` in the shaders.
    pub groove: [f32; 2],
}

/// The most features that any species bark has around or along one repeat, before the size of
/// its grooves changes that.
const LARGEST_COUNT: u8 = 134;

/// The size of the grooves for the shaders, which divide counts of features by it and round
/// the result.
///
/// Where a count falls on a half, the last bit decides which way it rounds, and a different
/// count is a different picture. This moves the size by a millionth, up or down, so that the
/// shaders round as double precision does.
fn groove_size(scale: f64) -> f32 {
    let agree = |size: f32| {
        (1..=LARGEST_COUNT)
            .filter(|&count| {
                let exact = (f64::from(count) / scale).round();
                f64::from((f32::from(count) / size + 0.5).floor()) == exact
            })
            .count()
    };
    let [below, above] = [1. - 1e-6, 1. + 1e-6].map(|shift| (scale * shift) as f32);
    if agree(above) > agree(below) {
        above
    } else {
        below
    }
}

/// The seed of the tunnels of moth larvae in the plant's bark, or `None` if it has none.
pub(super) fn tunnels(r: &Recipe, seed: u32) -> Option<u32> {
    (donor(r) == "Scribbly Gum" && r.bark_type == "scribbly").then(|| seed.wrapping_add(5167))
}

/// The bark of a plant's recipe. `kind` is the kind of bark it has, normally the recipe's
/// `bark_type`.
pub(super) fn bark(r: &Recipe, kind: &str) -> Bark {
    let mut species = donor(r);
    let mut kind = kind;
    let mut groove = [r.groove_scale, r.groove_depth];
    if species == r.species {
        match (species, kind) {
            // The stem of the ant tree is smooth and sheds small thin plates.
            ("Ant Tree", "shaggy") => {
                kind = "mottled";
                groove[1] = 0.6;
            }
            // Papery plates in no order, with dark gaps between them.
            ("Dahurian Birch", "scroll") => {
                kind = "mottled";
                groove = [0.4 * groove[0], 3. * groove[1]];
            }
            // These borrow the leaf bases of a related palm.
            ("Licuri Palm" | "Jelly Palm" | "Caranday Palm", "ringed") => species = "Date Palm",
            _ => {}
        }
    }

    let groove = [groove_size(groove[0]), groove[1] as f32];
    let form = form(species, kind, groove);
    let gum = form.shape == Shape::Shed;
    let [warm, cool] = if gum { shed_tints(species) } else { [0.; 2] };
    let sheet = form.shape == Shape::Sheets;
    let toned = matches!(form.shape, Shape::Sheets | Shape::Flakes | Shape::Hammered);
    let coat = match (form.shape, kind) {
        (Shape::Shed, _) => Coat::Skin,
        (Shape::Bare, "paper") => Coat::Paper,
        (Shape::Bare, "rainbow") => Coat::Rainbow,
        (Shape::Bare, "ringed") => Coat::Ringed,
        (Shape::Bare, _) => Coat::Plain,
        _ => Coat::Weathered,
    };

    // Smooth bark has little grain and hides its wear.
    let smooth = matches!(
        kind,
        "smooth" | "lenticel" | "satin" | "spotted" | "scribbly" | "mottled"
    );
    let birch = kind == "paper" && form.shape == Shape::Birch;
    let fine = smooth
        || sheet
        || birch
        || kind == "lace"
        || matches!(
            (species, kind),
            ("Himalayan Birch", "scroll") | ("Red Snakebark Maple", "fibrous")
        );
    let wear = match kind {
        _ if smooth || sheet => 0.25,
        "paper" => 0.45,
        "fine" => 0.6,
        _ => 1.,
    };
    let ash = match kind {
        "ironbark" => 0.2,
        _ if toned => 0.22,
        _ if fine => 0.45,
        _ => 0.74,
    };

    let (tint, inner_tint) = match (species, kind) {
        ("Quiver Tree", "smooth") => ([1.02, 0.88, 0.74], [0., 0.21, 0.52]),
        ("English Yew", "fibrous") => ([1.08, 0.96, 0.91], [-0.24, 0.14, 0.24]),
        ("River Birch", "paper") => ([0.95, 1.18, 1.43], [-0.09, -0.38, -0.61]),
        ("Tibetan Cherry", "satin") => ([1., 0.92, 0.89], [0., 0.75, 0.93]),
        ("Striped Maple", "satin") => ([1.; 3], [0., -0.09, 0.65]),
        ("Red Snakebark Maple", "fibrous") => ([1.; 3], [0., 0., 0.55]),
        (_, "lace" | "spotted") if !toned => ([0.98, 1., 0.98], [0.13, 0., -0.22]),
        _ => ([1.; 3], [0.; 3]),
    };
    let thorns = match (species, kind) {
        ("Sandbox Tree", "fine") => 13,
        ("Knob Thorn", "cork") => 5,
        ("Small Knobwood", "cork") => 7,
        ("Sacred Coral Tree", "cork") => 9,
        _ => 0,
    };
    let twiggy = matches!(
        (species, kind),
        ("Purple Willow" | "Creeping Willow", "smooth") | ("Pussy Willow", "fine")
    );
    let pores = match (species, kind) {
        _ if twiggy => [39., 64., 0.48],
        ("Red Osier Dogwood", "satin") | ("Common Dogwood", "smooth") => [26., 48., 0.84],
        _ => [0.; 3],
    };
    let traits = [
        (Trait::Eyes, form.shape == Shape::Aspen),
        (Trait::Healed, gum),
        (Trait::Spines, thorns == 13),
        (
            Trait::Girdled,
            (species, kind) == ("Cavanillesia platanifolia", "smooth"),
        ),
        (Trait::Edged, (species, kind) == ("Black Cherry", "plate")),
        (Trait::Bleached, (species, kind) == ("Aleppo Pine", "plate")),
        (
            Trait::Shredded,
            (species, kind) == ("Common Ninebark", "paper"),
        ),
        (
            Trait::Rusty,
            (species, kind) == ("Red Snakebark Maple", "fibrous"),
        ),
        (Trait::Powdered, gum && form.numbers[0] == POWDER),
        (Trait::Twiggy, twiggy),
    ]
    .into_iter()
    .filter(|&(_, present)| present)
    .fold(0, |bits, (name, _)| bits | name as u32);

    let mut numbers = [0.; 20];
    numbers[..form.numbers.len()].copy_from_slice(&form.numbers);
    Bark {
        shape: form.shape,
        coat,
        traits,
        // The relief of smooth bark is too shallow to show in the outline of a trunk.
        displaces: matches!(
            kind,
            "furrowed"
                | "plate"
                | "ironbark"
                | "stringybark"
                | "box"
                | "block"
                | "diamond"
                | "cork"
                | "shaggy"
                | "reticulate"
                | "fibrous"
                | "scaly"
        ) || evergreen(species, kind).is_some(),
        tint,
        fibre: if fine { 0.24 } else { 1. },
        inner_tint,
        thread: if kind == "stringybark" { 0.21 } else { 0.16 },
        ash,
        wear,
        warm,
        cool,
        face: if kind == "plate" {
            [11., 12.]
        } else {
            [24., 5.]
        },
        thorns,
        sockets: kind != "ringed",
        pores,
        numbers,
        tones: form.tones,
        groove,
    }
}

/// The species whose bark the plant has.
fn donor(r: &Recipe) -> &str {
    match r.bark_source.as_str() {
        "" | "native" => &r.species,
        source => source,
    }
}

/// A shape with the numbers and colours that vary it.
#[derive(Default)]
struct Form {
    shape: Shape,
    numbers: Vec<f32>,
    tones: [[f32; 3]; 3],
}

impl Form {
    fn new(shape: Shape, numbers: &[f32]) -> Self {
        Self {
            shape,
            numbers: numbers.to_vec(),
            ..Self::default()
        }
    }
}

fn form(species: &str, kind: &str, groove: [f32; 2]) -> Form {
    use Shape::*;
    let special = shed(species, kind)
        .or_else(|| tree_fern(species, kind))
        .or_else(|| evergreen(species, kind))
        .or_else(|| stubs(species, kind))
        .or_else(|| sheets(species, kind))
        .or_else(|| flakes(species, kind, groove))
        .or_else(|| cane(species, kind));
    if let Some(form) = special {
        return form;
    }
    match (species, kind) {
        ("Operculicarya pachypus", "cork") => Form::new(Warty, &[]),
        ("Hackberry", "cork") => Form::new(Corky, &[]),
        ("Shagbark Hickory" | "Shellbark Hickory", "shaggy") => Form::new(Hickory, &[]),
        ("Tamboti", "block") => Form::new(Tiled, &[21.]),
        ("American Persimmon", "block") => Form::new(Tiled, &[17.]),
        // Blocks between crossing cracks. Most other `block` bark has long splits instead.
        ("Red Bloodwood" | "Marri", "block") => Form::new(Blocks, &[]),
        ("European Hornbeam", "smooth") => Form::new(Fluted, &[13., 2., 0.28, 0.39]),
        ("Blue Palo Verde" | "Fever Tree", "smooth") => {
            Form::new(Fluted, &[8., 3., 0.104, 0.14, 0.12])
        }
        (
            "European Beech"
            | "American Beech"
            | "African Baobab"
            | "Grandidier’s Baobab"
            | "Indian Banyan"
            | "Moreton Bay Fig"
            | "Sacred Fig"
            | "Silk Floss Tree"
            | "Common Box",
            "smooth",
        ) => Form::new(Fluted, &[8., 3., 0.104, 0.14]),
        ("Striped Maple", "satin") => Form::new(Striped, &[19., 0.7]),
        ("Red Snakebark Maple", "fibrous") => Form::new(Striped, &[24., 1.05]),
        ("Tibetan Cherry", "satin") => Form::new(Polished, &[]),
        ("Japanese Maple", "lenticel") => Form::new(Banded, &[0.32, 0.45, 0.26, 0.19, 0.15]),
        ("Red Maple", "lenticel") => Form::new(Plated, &[]),
        ("Silver Birch", "paper") => birch([17., 6., 15., 0.122], 0.73, 0.51),
        ("Paper Birch", "paper") => birch([17., 6., 15., 0.122], 0.775, 0.19),
        ("Mountain Birch", "paper") => birch([17., 6., 15., 0.122], 0.64, 0.55),
        ("River Birch", "paper") => {
            Form::new(Birch, &[17., 11., 15., 0.33, 0.039, 0.55, 0.19, 0.62, 0.22])
        }
        ("Himalayan Birch", "scroll") => {
            Form::new(Birch, &[11., 6., 9., 0.122, 0.013, 0.775, 0.12, 0.3, 0.036])
        }
        ("Quaking Aspen", "lenticel") => Form::new(Aspen, &[28.]),
        ("European Aspen", "lenticel") => Form::new(Poplar, &[7., 23.]),
        ("Bigtooth Aspen", "lenticel") => Form::new(Poplar, &[11., 27.]),
        ("Coast Redwood", "fibrous") => Form::new(StringyFurrows, &[14., 2., 96., 7., 0.43]),
        ("Giant Sequoia", "fibrous") => Form::new(StringyFurrows, &[10., 2., 77., 7., 0.57]),
        ("Dawn Redwood", "fibrous") => Form::new(StringyFurrows, &[19., 2., 96., 13., 0.43]),
        ("Bald Cypress", "fibrous") => Form::new(StringyFurrows, &[22., 4., 96., 7., 0.29]),
        ("Western Redcedar", "fibrous") => Form::new(Strips, &[]),
        ("Wollemi Pine", "scaly") => Form::new(Nodules, &[]),
        ("Paraná Pine", "scaly") => Form::new(FlakingScales, &[12., 31.]),
        (
            "Norway Spruce"
            | "Black Spruce"
            | "Norfolk Island Pine"
            | "Sitka Spruce"
            | "West Himalayan Spruce"
            | "Bunya Pine"
            | "Mountain Pine"
            | "White Spruce"
            | "Red Spruce"
            | "Engelmann Spruce"
            | "Serbian Spruce"
            | "Oriental Spruce"
            | "Blue Spruce",
            "scaly",
        ) => Form::new(FlakingScales, &[24., 22.]),
        ("European Larch", "scaly") => Form::new(Larch, &[20., 6., 0.12, 0.09]),
        ("Japanese Larch", "scaly") => Form::new(Larch, &[26., 11., 0.09, 0.21]),
        ("Tamarack", "scaly") => Form::new(Larch, &[34., 19., 0.12, 0.09]),
        ("Loop-root Mangrove", "box") => Form::new(Horizontal, &[]),
        (
            "Fiddle-leaf Fig" | "Lancewood" | "Lilly Pilly" | "Sweet Orange" | "Tawa"
            | "Chilean Firebush" | "Golden Wattle" | "Golden Chain Tree" | "Persian Silk Tree"
            | "Tualang" | "Sandbox Tree",
            "fine",
        ) => Form::new(FineGrained, &[]),
        ("Sweet Birch", "satin") => Form::new(Cherry, &[1.]),
        (_, "satin") => Form::new(Cherry, &[0.]),
        (_, "smooth") => Form::new(Lenticels, &[19., 73., 0.3, 0.3]),
        (_, "lenticel") => Form::new(Lenticels, &[11., 37., 0.55, 1.]),
        (_, "spotted") => Form::new(Terraces, &[0.]),
        (_, "lace") => Form::new(Terraces, &[1.]),
        (_, "ribbon") => Form::new(Terraces, &[2.]),
        (_, "scribbly") => Form::new(Terraces, &[3.]),
        (_, "fibrous") => Form::new(Fibrous, &[0.]),
        (_, "stringybark") => Form::new(Fibrous, &[1.]),
        (_, "ironbark") => Form::new(Fibrous, &[2.]),
        (_, "box") => Form::new(Fibrous, &[3.]),
        (_, "scaly") => Form::new(Scaly, &[]),
        _ => fractures(species, kind).unwrap_or_default(),
    }
}

/// White birch bark. `pores` are the pores and sheets that have the same size on several
/// species, `tear` is the level of the noise where sheets have come away, and `dark` is how
/// dark the bark is there.
fn birch(pores: [f32; 4], tear: f32, dark: f32) -> Form {
    let [across, sheets, along, chips] = pores;
    let numbers = [across, sheets, along, chips, 0.013, tear, dark, 0.3, 0.11];
    Form::new(Shape::Birch, &numbers)
}

/// Bark with long splits, or `None` if `kind` has none.
fn fractures(species: &str, kind: &str) -> Option<Form> {
    // Splits around and along the trunk, forks, width, cracks across and raggedness.
    let profile = match (species, kind) {
        ("Douglas Fir", "furrowed") => [10., 3., 26., 0.29, 0.16, 1.18],
        ("Aleppo Pine", "plate") => [11., 5., 28., 0.2, 0.66, 1.05],
        ("Apricot Tree", "furrowed") => [15., 9., 23., 0.23, 0.85, 1.],
        ("Ginkgo", "reticulate") => [16., 9., 23., 0.245, 0.28, 0.93],
        (_, "furrowed") => [18., 5., 32., 0.235, 0.24, 0.83],
        (_, "reticulate") => [16., 6., 23., 0.245, 0.28, 0.93],
        (_, "diamond") => [13., 5., 16., 0.29, 0.24, 0.83],
        (_, "plate") => [14., 7., 32., 0.235, 0.88, 1.22],
        (_, "block") => [10., 7., 23., 0.235, 0.91, 1.22],
        (_, "cork") => [13., 5., 32., 0.29, 0.64, 1.8],
        (_, "shaggy") => [17., 3., 34., 0.19, 0.24, 0.83],
        _ => return None,
    };
    let lean = match kind {
        "diamond" => 3.,
        "reticulate" => 2.,
        _ => 0.,
    };
    let [open, depth] = if lean > 0. { [0.8, 0.97] } else { [0.54, 0.63] };
    let [rows, width, crossing] = if kind == "block" {
        [19., 0.15, 0.82]
    } else {
        [32., 0.105, 0.64]
    };
    // What colours the edges of a split, its wander and its splinters.
    let stain = match (species, kind) {
        ("Northern Red Oak", "reticulate") => [0.34, 0., 0.],
        ("Ginkgo", "reticulate") => [0., 0.21, 0.],
        _ => [0., 0., 0.12],
    };
    let inner = match (species, kind) {
        ("Douglas Fir", "furrowed") => 2.,
        (_, "shaggy") => 1.,
        _ => 0.,
    };
    let numbers = [
        profile[0],
        profile[1],
        profile[2],
        profile[3],
        profile[4],
        profile[5],
        lean,
        if kind == "diamond" { 0.53 } else { 0.41 },
        open,
        depth,
        rows,
        width,
        crossing,
        if kind == "cork" { 0.42 } else { 0.2 },
        if kind == "shaggy" { 0.43 } else { 0.18 },
        stain[0],
        stain[1],
        stain[2],
        if kind == "block" { 0.23 } else { 0. },
        inner,
    ];
    Some(Form::new(Shape::Fractured, &numbers))
}

/// The kinds of gum bark that sheds in patches: broad sheets, spots, powder and the tunnels
/// of moth larvae. All but the first match constants in `flora_bark_forms.wesl`.
const PATCHES: f32 = 0.;
const SPOTS: f32 = 1.;
const POWDER: f32 = 2.;
const TUNNELS: f32 = 3.;

/// Gum bark that sheds in patches of several ages.
fn shed(species: &str, kind: &str) -> Option<Form> {
    let (native, numbers) = match species {
        "River Red Gum" => ("spotted", [PATCHES, 6., 3., 0.41]),
        "Blakely’s Red Gum" | "Mountain Grey Gum" => ("spotted", [PATCHES, 6., 3., 0.42]),
        "Snow Gum" => ("spotted", [PATCHES, 7., 2., 0.44]),
        "Sydney Red Gum" => ("spotted", [PATCHES, 5., 4., 0.4]),
        "Spotted Gum" => ("spotted", [SPOTS, 12., 7., 0.2]),
        "Ghost Gum" => ("spotted", [POWDER, 5., 2., 0.06]),
        "Scribbly Gum" => ("scribbly", [TUNNELS, 6., 4., 0.16]),
        "Sugar Gum" => ("lace", [PATCHES, 6., 3., 0.5]),
        "Karri" => ("spotted", [PATCHES, 4., 2., 0.42]),
        "Salmon Gum" => ("satin", [PATCHES, 5., 2., 0.24]),
        "Lemon-scented Gum" | "Mountain Gum" | "Yellow Gum" => ("smooth", [PATCHES, 5., 3., 0.19]),
        "Wandoo" => ("smooth", [PATCHES, 6., 3., 0.3]),
        "Forest Red Gum" => ("mottled", [PATCHES, 6., 3., 0.47]),
        _ => return None,
    };
    (native == kind).then(|| Form::new(Shape::Shed, &numbers))
}

/// How warm the new skin of a gum is, and how cool the old.
fn shed_tints(species: &str) -> [f32; 2] {
    match species {
        "River Red Gum" => [0.132, 0.132],
        "Blakely’s Red Gum" | "Mountain Grey Gum" => [0.077, 0.136],
        "Snow Gum" => [0.015, 0.09],
        "Sydney Red Gum" => [0.07, 0.12],
        "Spotted Gum" => [0.02, 0.06],
        "Ghost Gum" => [0.017, 0.028],
        "Scribbly Gum" => [0.025, 0.06],
        "Sugar Gum" => [0.1, 0.15],
        "Karri" => [0.164, 0.14],
        "Salmon Gum" => [0.05, 0.075],
        "Wandoo" => [0.095, 0.078],
        "Forest Red Gum" => [0.115, 0.126],
        _ => [0.065, 0.07],
    }
}

/// The stems of New Zealand's tree ferns.
fn tree_fern(species: &str, kind: &str) -> Option<Form> {
    if kind != "fibrous" {
        return None;
    }
    Some(match species {
        "Mamaku" => Form::new(Shape::FrondScars, &[]),
        "Whekī" | "Kātote" => Form::new(Shape::FrondFibres, &[119., 15., 37.]),
        // The thickest and softest mat.
        "Whekī-ponga" => Form::new(Shape::FrondFibres, &[83., 9., 21.]),
        _ => return None,
    })
}

/// The stems of palms, cypresses and other evergreens with bark of their own.
fn evergreen(species: &str, kind: &str) -> Option<Form> {
    use Shape::*;
    let bases = |across, along, bow, gap| [across, along, bow, gap, 1., 0., 0.];
    let rings = |rows| [rows, 0.14, 0.56, 0.106, 17., 0.28, 0., 0., 0.];
    Some(match (species, kind) {
        ("Tasmanian Tree Fern", "fibrous") => Form::new(RootMat, &[]),
        ("Date Palm", "ringed") => Form::new(LeafBases, &bases(4., 8., 0.049, 0.76)),
        ("Canary Island Date Palm", "ringed") => Form::new(LeafBases, &bases(3., 6., 0.071, 0.76)),
        ("Bismarck Palm" | "Doum Palm", "ringed") => {
            Form::new(LeafBases, &bases(4., 8., 0.049, 0.46))
        }
        ("Silver Tree Fern", "fibrous") => Form::new(LeafBases, &[7., 4., 0.049, 0., 1., 0., 1.]),
        ("Coconut Palm", "ringed") => Form::new(LeafRings, &rings(12.)),
        ("Chilean Wine Palm", "ringed") => Form::new(LeafRings, &rings(15.)),
        ("California Fan Palm", "ringed") => {
            Form::new(LeafRings, &[12., 0.14, 0.56, 0.106, 26., 0.28])
        }
        ("Traveller’s Tree", "ringed") => {
            Form::new(LeafRings, &[8., 0.14, 0.56, 0.106, 17., 0.28, 0.51])
        }
        ("Cuban Royal Palm", "fine") => Form::new(LeafRings, &[9., 0.079, 0.24, 0.032, 17., 0.03]),
        ("Siberian Fir", "fine") => {
            Form::new(LeafRings, &[16., 0.14, 0.56, 0.106, 17., 0.03, 0., 1.])
        }
        ("Dragon's Blood Tree", "fine") => {
            Form::new(LeafRings, &[12., 0.14, 0.56, 0.106, 17., 0.28, 0., 1., 1.])
        }
        ("Monkey Puzzle", "scaly") => Form::new(Folds, &[]),
        ("Kauri", "lace") => Form {
            tones: [[1.26, 1.34, 1.49], [0.17, -0.09, -0.36], [0.; 3]],
            ..Form::new(Hammered, &[])
        },
        ("Quiver Tree", "smooth") => Form::new(OchreFlakes, &[9., 7., 0.72]),
        ("Outeniqua Yellowwood", "plate") => Form::new(OchreFlakes, &[8., 8., 0.56]),
        ("Windmill Palm", "fibrous") => Form::new(LeafSheaths, &[]),
        ("English Yew", "fibrous") => Form::new(Yew, &[]),
        ("Italian Cypress", "fibrous") => Form::new(FibreRidges, &[18., 4., 12., 0.58, 0.67, 0.14]),
        ("Joshua Tree", "fibrous") => Form::new(FibreRidges, &[18., 8., 19., 0.93, 0.67, 0.81]),
        ("Cabbage Tree", "furrowed") => Form::new(FibreRidges, &[18., 4., 27., 0.58, 0.67, 0.81]),
        ("Monterey Cypress", "furrowed") => {
            Form::new(FibreRidges, &[12., 4., 12., 0.58, 0.46, 0.36])
        }
        _ => return None,
    })
}

/// The stems of a stout palm and a cycad, which keep the stubs of old leaves down to the
/// ground. Unlike those of the evergreens above, the stubs don't show in the trunk's outline.
fn stubs(species: &str, kind: &str) -> Option<Form> {
    let numbers = match species {
        "Jelly Palm" => [4., 8., 0.049, 0.76, 1., 0.],
        // Old cycad stems are dark, with the scars packed close together.
        "Madagascar Cycad" => [7., 25., 0.049, 0.76, 0.6, -0.36],
        _ => return None,
    };
    (kind == "ringed").then(|| Form::new(Shape::LeafBases, &numbers))
}

/// Bark that peels in thin sheets.
fn sheets(species: &str, kind: &str) -> Option<Form> {
    if kind != "scroll" || species == "Himalayan Birch" {
        return None;
    }
    // The sheets around and along the trunk, the share that has come away, the colours of the
    // skin below and of the dry edge, and the contrast between them.
    let form = |style: f32| {
        move |across, along, shed, under, lip, contrast| Form {
            tones: [under, lip, [0.; 3]],
            ..Form::new(Shape::Sheets, &[style, across, along, shed, contrast])
        }
    };
    // Loose around an unbroken skin, overlapping sideways, and curling.
    let [sheet, layers, curl] = [form(0.), form(1.), form(2.)];
    #[rustfmt::skip]
    let form = match species {
        "Yellow Birch" => curl(4., 17., 0.42, [0.76, 0.64, 0.48], [1.24, 1.21, 1.13], 1.15),
        "Dahurian Birch" => curl(4., 11., 0.6, [0.83, 0.6, 0.47], [1.17, 1.15, 1.12], 1.3),
        "Manchurian Birch" => curl(3., 10., 0.42, [0.98, 0.72, 0.52], [1.12, 1.1, 1.06], 0.95),
        "Broad-leaved Paperbark" => layers(9., 2., 0.4, [0.98, 0.79, 0.6], [1.09, 1.09, 1.08], 1.1),
        "Narrow-leaved Paperbark" => layers(11., 2., 0.42, [0.9, 0.78, 0.65], [1.1, 1.1, 1.08], 1.1),
        "Coastal Tea Tree" => layers(13., 2., 0.45, [0.88, 0.77, 0.66], [1.1, 1.08, 1.04], 1.),
        "Paperbark Maple" => sheet(5., 5., 0.38, [0.77, 0.72, 0.72], [1.24, 1.42, 1.5], 1.),
        "Andean Polylepis" => layers(10., 3., 0.45, [0.72, 0.58, 0.52], [1.2, 1.34, 1.4], 1.3),
        "Polylepis" | "Polylepis reticulata" | "Polylepis incana" | "Polylepis pauta" => {
            layers(10., 3., 0.45, [0.74, 0.62, 0.55], [1.17, 1.28, 1.33], 1.3)
        }
        "Strawberry Tree" => layers(14., 4., 0.42, [1.12, 0.79, 0.62], [1.08, 1.06, 1.04], 1.),
        "Gumbo Limbo" => sheet(5., 5., 0.3, [0.62, 0.9, 0.79], [1.24, 1.42, 1.48], 1.),
        "Amburana cearensis" => sheet(5., 5., 0.36, [0.9, 1.03, 0.92], [1.22, 1.35, 1.38], 1.),
        "Gugal" => sheet(4., 4., 0.4, [0.78, 1.02, 0.8], [1.17, 1.2, 1.15], 1.),
        "Common Parsley Tree" => sheet(5., 5., 0.35, [0.87, 0.78, 0.76], [1.2, 1.26, 1.24], 1.),
        "Blue Thorn" => sheet(5., 5., 0.38, [0.83, 0.75, 0.61], [1.13, 1.12, 1.06], 1.),
        "Three-hook Thorn" => sheet(5., 6., 0.4, [0.78, 0.71, 0.6], [1.15, 1.13, 1.06], 1.),
        "Paperbark Thorn" => sheet(6., 5., 0.42, [0.79, 0.72, 0.61], [1.13, 1.12, 1.06], 1.),
        "Paperbark Albizia" => sheet(4., 3., 0.45, [1.16, 1.17, 1.16], [0.87, 0.65, 0.49], 1.),
        "Peeling Plane" => sheet(4., 3., 0.42, [0.6, 0.47, 0.37], [1.2, 1.17, 1.1], 1.),
        "Velvet Corkwood" => sheet(5., 5., 0.27, [0.84, 0.92, 0.75], [1.12, 1.11, 1.05], 1.),
        "Tall Corkwood" => sheet(5., 5., 0.38, [0.68, 0.84, 0.58], [1.17, 1.12, 1.], 1.),
        "Glossy-leaved Corkwood" => sheet(5., 5., 0.3, [0.76, 0.86, 0.68], [1.16, 1.12, 1.02], 1.),
        "Satin-bark Corkwood" => sheet(4., 4., 0.25, [0.79, 0.9, 0.7], [1.1, 1.08, 1.02], 0.8),
        "Copper-stem Corkwood" => sheet(5., 5., 0.45, [0.45, 0.8, 0.72], [1.2, 1.24, 1.16], 1.),
        "African Myrrh" => sheet(5., 5., 0.27, [0.77, 0.86, 0.68], [1.15, 1.12, 1.07], 0.8),
        "Kānuka" => layers(12., 2., 0.6, [0.66, 0.56, 0.48], [1.32, 1.3, 1.24], 1.7),
        "Mountain Holly" => layers(8., 6., 0.5, [0.82, 0.76, 0.68], [1.2, 1.2, 1.18], 1.35),
        "Green Corkwood" => sheet(7., 7., 0.62, [0.83, 0.98, 0.73], [1.7, 1.33, 1.12], 1.),
        "Kawaka" => layers(9., 2., 0.36, [1.2, 0.78, 0.52], [1.1, 1.12, 1.12], 1.1),
        "Pāhautea" => layers(11., 2., 0.4, [1.02, 0.74, 0.6], [1.16, 1.2, 1.2], 1.15),
        "Hall’s Tōtara" => layers(13., 5., 0.36, [0.94, 0.68, 0.56], [1.1, 1.12, 1.1], 0.9),
        _ => sheet(5., 4., 0.42, [1.08, 0.9, 0.76], [1.16, 1.1, 1.], 1.),
    };
    Some(form)
}

/// Smooth bark that sheds small brittle scales, coloured as old skin, fresh scars and worn
/// scars.
fn flakes(species: &str, kind: &str, groove: [f32; 2]) -> Option<Form> {
    // Planes shed larger plates than the others, whatever the size of their grooves.
    let plates = match (species, kind) {
        ("American Sycamore", "lace") => {
            Some([[0.62, 0.56, 0.52], [1.08, 1.1, 1.14], [0.92, 0.9, 0.84]])
        }
        ("Oriental Plane", "lace") => {
            Some([[0.72, 0.7, 0.64], [1.32, 1.27, 1.06], [1.02, 1.03, 0.9]])
        }
        ("Sycamore Maple", "lace") => {
            Some([[0.9, 0.91, 0.92], [1.17, 1.02, 0.91], [1.02, 1., 0.97]])
        }
        _ => None,
    };
    if let Some(tones) = plates {
        return Some(Form {
            tones,
            ..Form::new(Shape::Flakes, &[groove_size(0.8), 1.])
        });
    }
    if kind != "mottled" {
        return None;
    }
    let tones = match species {
        "Lacebark Pine" => [[0.86, 0.95, 0.77], [1.2, 1.28, 1.34], [0.94, 0.82, 0.83]],
        "Chinese Elm" => [[0.86, 0.9, 0.9], [1.24, 1., 0.76], [0.93, 1., 0.94]],
        "Chinese Zelkova" => [[0.87, 0.9, 0.9], [1.24, 0.98, 0.77], [0.96, 1., 0.98]],
        "Japanese Stewartia" => [[0.85, 0.86, 0.9], [1.25, 1.03, 0.84], [1.02, 0.84, 0.72]],
        "Guava" | "Strawberry Guava" => [[0.94, 0.9, 0.85], [1.05, 1.16, 1.02], [1.1, 0.97, 0.83]],
        "Chinese Quince" => [[0.88, 0.9, 0.86], [1.19, 1.1, 0.84], [0.88, 1., 0.8]],
        "Leopard Tree" => [[0.76, 0.78, 0.76], [1.14, 1.12, 1.05], [0.98, 0.98, 0.91]],
        "Commiphora leptophloeos" => [[1.13, 0.94, 0.78], [0.84, 1.03, 0.82], [1.02, 0.94, 0.8]],
        "Queensland Kauri" => [[1.28, 1.29, 1.36], [1.32, 1.12, 0.94], [1.42, 1.37, 1.35]],
        "Dahurian Birch" => [[1.27, 1.31, 1.33], [0.6, 0.48, 0.42], [1.06, 0.95, 0.87]],
        "Ant Tree" => [[1.3, 1.31, 1.3], [1.62, 1.55, 1.38], [1.44, 1.42, 1.36]],
        "White Kirkia" => [[0.9, 0.9, 0.9], [1.1, 1.08, 1.03], [0.99, 0.98, 0.95]],
        _ => [[0.87, 0.88, 0.89], [1.13, 1.1, 1.04], [1.01, 0.97, 0.92]],
    };
    Some(Form {
        tones,
        ..Form::new(Shape::Flakes, &groove)
    })
}

/// Cane-like palm stems: how many leaf scars there are along them and how dark those are.
fn cane(species: &str, kind: &str) -> Option<Form> {
    let numbers = match species {
        "Açaí Palm" | "Solitary Açaí Palm" => [22., 0.8],
        "Walking Palm" => [17., 0.8],
        "Iriartea deltoidea" => [15., 0.8],
        "Oenocarpus bataua" => [15., 0.9],
        "Quindío Wax Palm" => [12., 1.],
        "Ceroxylon vogelianum" => [16., 1.],
        "Peach Palm" => [22., 0.9],
        "Bactris major" => [27., 0.9],
        "Geonoma schottiana" => [34., 0.8],
        "Geonoma undata" => [30., 0.8],
        "Golden Cane Palm" | "Madagascar Cane Palm" => [22., 0.8],
        "Chrysalidocarpus decipiens" => [19., 0.7],
        "Baron’s Palm" => [18., 0.8],
        "Large-leaved Dragon Tree" => [46., 0.55],
        _ => return None,
    };
    (kind == "ringed").then(|| Form::new(Shape::Cane, &numbers))
}

impl Bark {
    /// Softens the fibres and wear, as on smooth bark.
    pub fn softened(self) -> Self {
        Self {
            fibre: 0.24,
            wear: 0.25,
            ..self
        }
    }

    /// The words that describe the bark to the shaders, in the order of `BarkForm` in
    /// `flora_paint_common.wesl`.
    pub fn words(&self) -> [u32; 56] {
        let mut words = [0; 56];
        let mut put = |at: usize, values: &[f32]| {
            for (word, value) in words[at..].iter_mut().zip(values) {
                *word = value.to_bits();
            }
        };
        put(4, &self.tint);
        put(7, &[self.fibre]);
        put(8, &self.inner_tint);
        put(
            11,
            &[self.thread, self.ash, self.wear, self.warm, self.cool],
        );
        put(16, &self.face);
        put(20, &self.pores);
        put(24, &self.numbers);
        for (i, tone) in self.tones.iter().enumerate() {
            put(44 + 4 * i, tone);
        }
        words[..4].copy_from_slice(&[
            self.shape as u32,
            self.coat as u32,
            self.traits,
            u32::from(self.displaces),
        ]);
        words[18] = self.thorns;
        words[19] = u32::from(self.sockets);
        words
    }
}

/// Width and height of [`tunnel_ink`]'s picture, in pixels. `flora_maps.wesl` has the same
/// value.
pub(super) const TUNNEL_SIZE: usize = 1024;

/// Draws the tunnels that moth larvae leave in bark, on a picture that repeats in both
/// directions. Each byte is how much of a pixel is covered, row by row.
///
/// A larva turns back and forth as it tunnels, so each scribble is one unbroken zigzag that
/// wanders in its own direction.
#[expect(clippy::approx_constant, reason = "the source's value")]
pub(super) fn tunnel_ink(seed: u32) -> Vec<u8> {
    // How far a larva moves at a time, in pixels.
    const STEP: f64 = 0.7;
    let size = TUNNEL_SIZE as f64;
    let wrap = |cell: f64| cell.rem_euclid(size) as usize;
    let mut ink = vec![0_u8; TUNNEL_SIZE * TUNNEL_SIZE];
    let mut rng = Rng::new(seed);
    for _ in 0..34 {
        let mut x = rng.next_f64() * size;
        let mut y = rng.next_f64() * size;
        let mut heading = rng.next_f64() * TAU;
        let turn = (rng.next_f64() - 0.5) * 0.004;
        let wave = 26. + 34. * rng.next_f64();
        let sweep = 0.75 + 0.5 * rng.next_f64();
        let length = 380. + 620. * rng.next_f64();
        let phase = rng.next_f64() * 6.28;
        let mut walked = 0.;
        while walked < length {
            // The swings open out as the larva grows, and the tunnel widens.
            let grown = walked / length;
            heading += turn + (rng.next_f64() - 0.5) * 0.09;
            let angle = (walked / wave) * TAU + phase + 2. * (walked / 71.).sin();
            let swing = sweep * (0.5 + grown) * angle.sin();
            x += STEP * (heading + swing * 1.3).cos();
            y += STEP * (heading + swing * 1.3).sin();
            let radius = 1. + 0.7 * grown;

            // Cover the pixels around the larva.
            for row in -2..=2 {
                for column in -2..=2 {
                    let [a, b] = [x.floor() + f64::from(column), y.floor() + f64::from(row)];
                    let distance = (a + 0.5 - x).hypot(b + 0.5 - y);
                    let cover = (255. * (radius + 0.5 - distance).clamp(0., 1.)).round() as u8;
                    let pixel = &mut ink[wrap(b) * TUNNEL_SIZE + wrap(a)];
                    *pixel = cover.max(*pixel);
                }
            }
            walked += STEP;
        }
    }
    ink
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flora_maps::{Painter, Part, encode};
    use futures_lite::future::block_on;
    use procgena_flora::FloraOptions;

    #[test]
    fn grooves_round_as_in_double_precision() {
        // Every one of these sizes puts some count of features on a half.
        for scale in [0.72, 0.8, 1.024, 1.12] {
            let size = groove_size(scale);
            for count in 1..=LARGEST_COUNT {
                let exact = (f64::from(count) / scale).round();
                let rounded = (f32::from(count) / size + 0.5).floor();
                assert_eq!(f64::from(rounded), exact, "{count} at {scale}");
            }
        }
    }

    #[test]
    fn a_species_bark_needs_its_own_kind() {
        let plant = |species: &str, bark_source: &str, kind: &str| {
            let r = Recipe {
                species: species.into(),
                bark_source: bark_source.into(),
                bark_type: kind.into(),
                groove_scale: 1.,
                groove_depth: 1.,
                ..Recipe::default()
            };
            bark(&r, kind)
        };
        // A fir's cork ridges are furrowed bark, and turn to ordinary scales with another kind.
        let oak = plant("English Oak", "native", "scaly");
        assert_eq!(plant("Douglas Fir", "native", "scaly"), oak);
        // An oak with a fir's bark has the fir's ridges.
        let fir = plant("Douglas Fir", "native", "furrowed");
        assert_eq!(plant("English Oak", "Douglas Fir", "furrowed"), fir);
        assert_ne!(plant("English Oak", "native", "furrowed"), fir);
    }

    /// Checks the bark of every tree and shrub against that of ProcThreeTree, those that the
    /// catalogue doesn't list yet included.
    ///
    /// Record it first with `flora/tools/bark.mjs`, and set `PROCGENA_FLORA_BARK` to the
    /// folder, or the test does nothing. `PROCGENA_FLORA_SPECIES` picks the cases: parts of
    /// their labels, separated by commas.
    #[test]
    #[ignore = "requires a GPU and recorded bark"]
    fn bark_matches_treegen() {
        let Some(folder) = std::env::var_os("PROCGENA_FLORA_BARK") else {
            return;
        };
        let folder = std::path::PathBuf::from(folder);
        let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
        let words: Vec<_> = words.split(',').collect();
        let cases = std::fs::read(folder.join("cases.json")).unwrap();
        let cases: Vec<(String, Recipe)> = serde_json::from_slice(&cases).unwrap();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let painter = Painter::default();

        // The mean errors of the colour, the normals and the other maps, in steps of 1/255, and
        // the share of pixels where any channel is off by more than 8 steps.
        let mut results = vec![];
        for (i, (label, settings)) in cases.into_iter().enumerate() {
            if !words.iter().any(|word| label.contains(word)) {
                continue;
            }
            let recorded = std::fs::read(folder.join(format!("{i}.rgba"))).unwrap();
            let options = FloraOptions {
                default_seed: settings.seed,
                recipe: settings,
                ..FloraOptions::default()
            };
            let mut encoder = device.create_command_encoder(&Default::default());
            // Species outside the catalogue would fail the usual checks of the options.
            let maps = encode(
                &painter,
                &device,
                &mut encoder,
                &options,
                None,
                Part::Bark,
                None,
                false,
            )
            .unwrap()
            .download(&device, &queue, encoder)
            .unwrap();
            let painted = [maps.albedo, maps.normal, maps.orm];
            let size = painted[0].len();
            assert_eq!(recorded.len(), 3 * size, "{label}");
            let mut off = vec![false; size / 4];
            let mut errors = [0.; 4];
            for (map, painted) in painted.iter().enumerate() {
                let recorded = &recorded[map * size..][..size];
                for (k, (a, b)) in painted.iter().zip(recorded).enumerate() {
                    let error = a.abs_diff(*b);
                    errors[map] += f64::from(error) / size as f64;
                    off[k / 4] |= error > 8;
                }
            }
            errors[3] = off.iter().filter(|&&off| off).count() as f64 / off.len() as f64;
            results.push((label, errors));
        }

        let worst = |i: usize| results.iter().map(|(_, e)| e[i]).fold(0., f64::max);
        eprintln!(
            "{} pictures, worst mean error {:.3} colour, {:.3} normal, {:.3} other, {:.2}% off",
            results.len(),
            worst(0),
            worst(1),
            worst(2),
            100. * worst(3),
        );
        let wrong: Vec<_> = results
            .iter()
            .filter(|(_, e)| e[..3].iter().any(|&error| error > 0.5) || e[3] > 0.005)
            .map(|(label, [a, b, c, off])| {
                format!("{label}: {a:.3} {b:.3} {c:.3} {:.2}%", 100. * off)
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "{} pictures differ:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}
