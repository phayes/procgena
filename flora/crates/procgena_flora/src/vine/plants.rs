//! What each hanging and climbing plant looks like. After ProcThreeTree 2.31.0,
//! `hanging/plants.js`; see `flora/LICENSE-TreeGen`.

/// A plant that can hang or climb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "each variant is a plant's own name")]
pub enum VinePlant {
    EnglishIvy,
    VariegatedIvy,
    BostonIvy,
    VirginiaCreeper,
    CreepingJenny,
    GoldenPothos,
    StarJasmine,
    Bougainvillea,
    TrailingPetunia,
    IvyGeranium,
}

/// How a plant grows on its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VineHabit {
    /// In strands that hang down.
    Hang,
    /// In shoots that creep over the surface.
    Climb,
    /// In creeping shoots, and in strands where the surface ends.
    Both,
}

/// The shape of a plant's flowers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowerForm {
    /// An open cup of five petals.
    Cup,
    /// Five narrow petals, twisted like a pinwheel.
    Pinwheel,
    /// Three papery leaves around a tiny flower.
    Bracts,
    /// A wide trumpet with a ruffled rim.
    Trumpet,
    /// Five broad petals.
    Petals,
}

/// A plant's flowers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VineFlower {
    /// Their shape.
    pub form: FlowerForm,
    /// Width of one flower in metres.
    pub size: f32,
    /// How many grow together in a cluster.
    pub count: u32,
    /// Colour of the middle, as `0xRRGGBB`. `None` for a darker tone of the
    /// petals.
    pub eye: Option<u32>,
    /// How many clusters grow at a leaf, as a share.
    pub bloom: f32,
}

/// What a plant looks like. Lengths are in metres and colours are sRGB values
/// written as `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VineTraits {
    /// The common name, such as `"English Ivy"`.
    pub name: &'static str,
    /// The botanical name.
    pub latin: &'static str,
    /// How the plant grows in nature.
    pub habit: VineHabit,
    /// Length of a leaf blade.
    pub size: f32,
    /// Distance between the places on a shoot where leaves grow.
    pub gap: f32,
    /// Length of the leaf stalk as a share of the blade.
    pub petiole: f32,
    /// Leaves grow in pairs instead of singly.
    pub pair: bool,
    /// Leaflets that spread from the end of one stalk.
    pub fingers: u32,
    /// How strongly a shoot falls: 1 hangs straight down, and 0.3 arches.
    pub droop: f32,
    /// Radius of a shoot.
    pub stem: f32,
    /// Roughness of the leaves, from 0 (glossy) to 1 (matte).
    pub roughness: f32,
    /// Colour of older shoots.
    pub bark: u32,
    /// Colour of a full-grown leaf, of its veins and of a young leaf.
    pub leaf: u32,
    pub vein: u32,
    pub young: u32,
    /// How strongly the veins stand out, from 0 to 1.
    pub rib: f32,
    /// Colour of a pale rim around the leaf.
    pub margin: Option<u32>,
    /// Colour of grey patches on the leaf.
    pub patch: Option<u32>,
    /// Colour of streaks between the veins.
    pub splash: Option<u32>,
    /// The right half of a leaf's outline, from the tip to the stalk: x, y and
    /// whether the point is a sharp corner (1) or rounded (0). The leaf is 1
    /// long, with its stalk at the bottom, and its left half mirrors the right.
    pub outline: &'static [[f32; 3]],
    /// Where the main veins end, besides the one to the tip. Those on the right
    /// are mirrored on the left.
    pub lobes: &'static [[f32; 2]],
    /// Side veins on each side of a main vein.
    pub ribs: u32,
    /// Depth of the teeth along the edge.
    pub teeth: f32,
    /// Width of the outline as a factor.
    pub widen: f32,
    /// Its flowers, if it has any.
    pub flower: Option<VineFlower>,
}

const IVY: [[f32; 3]; 14] = [
    [0.0, 1.0, 1.0],
    [0.07, 0.86, 0.0],
    [0.135, 0.68, 0.0],
    [0.215, 0.605, 0.0],
    [0.34, 0.625, 0.0],
    [0.5, 0.64, 1.0],
    [0.43, 0.48, 0.0],
    [0.355, 0.335, 0.0],
    [0.37, 0.235, 0.0],
    [0.43, 0.12, 1.0],
    [0.31, 0.045, 0.0],
    [0.16, 0.03, 0.0],
    [0.05, 0.085, 0.0],
    [0.0, 0.13, 1.0],
];
const HEART: [[f32; 3]; 10] = [
    [0.0, 1.0, 1.0],
    [0.07, 0.9, 0.0],
    [0.19, 0.75, 0.0],
    [0.31, 0.56, 0.0],
    [0.375, 0.37, 0.0],
    [0.35, 0.19, 0.0],
    [0.25, 0.07, 0.0],
    [0.13, 0.045, 0.0],
    [0.045, 0.09, 0.0],
    [0.0, 0.15, 1.0],
];
const OVAL: [[f32; 3]; 9] = [
    [0.0, 1.0, 1.0],
    [0.045, 0.92, 0.0],
    [0.13, 0.78, 0.0],
    [0.2, 0.6, 0.0],
    [0.225, 0.43, 0.0],
    [0.19, 0.24, 0.0],
    [0.1, 0.09, 0.0],
    [0.025, 0.02, 0.0],
    [0.0, 0.0, 1.0],
];
const COIN: [[f32; 3]; 9] = [
    [0.0, 1.0, 0.0],
    [0.2, 0.965, 0.0],
    [0.38, 0.84, 0.0],
    [0.48, 0.62, 0.0],
    [0.48, 0.39, 0.0],
    [0.38, 0.18, 0.0],
    [0.21, 0.055, 0.0],
    [0.06, 0.03, 0.0],
    [0.0, 0.05, 1.0],
];
const POINTED: [[f32; 3]; 8] = [
    [0.0, 1.0, 1.0],
    [0.08, 0.88, 0.0],
    [0.23, 0.7, 0.0],
    [0.345, 0.47, 0.0],
    [0.34, 0.24, 0.0],
    [0.22, 0.07, 0.0],
    [0.07, 0.01, 0.0],
    [0.0, 0.02, 1.0],
];
const BOSTON: [[f32; 3]; 17] = [
    [0.0, 1.0, 1.0],
    [0.1, 0.87, 0.0],
    [0.14, 0.79, 0.0],
    [0.2, 0.75, 0.0],
    [0.225, 0.68, 0.0],
    [0.33, 0.72, 0.0],
    [0.4, 0.73, 0.0],
    [0.5, 0.76, 1.0],
    [0.49, 0.62, 0.0],
    [0.51, 0.55, 0.0],
    [0.475, 0.42, 0.0],
    [0.47, 0.33, 0.0],
    [0.4, 0.2, 0.0],
    [0.27, 0.075, 0.0],
    [0.12, 0.04, 0.0],
    [0.04, 0.09, 0.0],
    [0.0, 0.15, 1.0],
];
const PELARGONIUM: [[f32; 3]; 13] = [
    [0.0, 0.96, 1.0],
    [0.12, 0.82, 0.0],
    [0.235, 0.755, 0.0],
    [0.36, 0.79, 0.0],
    [0.44, 0.78, 1.0],
    [0.43, 0.63, 0.0],
    [0.44, 0.54, 0.0],
    [0.49, 0.44, 1.0],
    [0.44, 0.29, 0.0],
    [0.34, 0.14, 0.0],
    [0.2, 0.06, 0.0],
    [0.08, 0.1, 0.0],
    [0.0, 0.18, 1.0],
];

/// What most of the plants share.
const USUAL: VineTraits = VineTraits {
    name: "",
    latin: "",
    habit: VineHabit::Hang,
    size: 0.05,
    gap: 0.035,
    petiole: 0.5,
    pair: false,
    fingers: 1,
    droop: 1.0,
    stem: 0.0016,
    roughness: 0.6,
    bark: 0x7c8a4c,
    leaf: 0x4a7b30,
    vein: 0x8aa85a,
    young: 0xa9c463,
    rib: 0.35,
    margin: None,
    patch: None,
    splash: None,
    outline: &POINTED,
    lobes: &[],
    ribs: 5,
    teeth: 0.0,
    widen: 1.0,
    flower: None,
};

const ENGLISH_IVY: VineTraits = VineTraits {
    name: "English Ivy",
    latin: "Hedera helix",
    habit: VineHabit::Both,
    size: 0.058,
    gap: 0.036,
    outline: &IVY,
    lobes: &[[0.5, 0.64], [0.43, 0.12]],
    ribs: 3,
    leaf: 0x2d5a2b,
    vein: 0xa9bd86,
    rib: 0.85,
    roughness: 0.48,
    ..USUAL
};
const VARIEGATED_IVY: VineTraits = VineTraits {
    name: "Variegated Ivy",
    latin: "Hedera helix ‘Glacier’",
    size: 0.05,
    gap: 0.033,
    leaf: 0x4c7350,
    vein: 0xa8bc93,
    rib: 0.35,
    margin: Some(0xece9c8),
    patch: Some(0x7f9c83),
    roughness: 0.6,
    ..ENGLISH_IVY
};
const BOSTON_IVY: VineTraits = VineTraits {
    name: "Boston Ivy",
    latin: "Parthenocissus tricuspidata",
    habit: VineHabit::Climb,
    size: 0.115,
    gap: 0.075,
    petiole: 0.75,
    stem: 0.0026,
    bark: 0x7a5b40,
    outline: &BOSTON,
    lobes: &[[0.5, 0.76]],
    ribs: 5,
    teeth: 0.012,
    widen: 0.93,
    leaf: 0x3f7a2c,
    vein: 0x8fb05c,
    rib: 0.5,
    young: 0xa4b04c,
    roughness: 0.42,
    ..USUAL
};
const VIRGINIA_CREEPER: VineTraits = VineTraits {
    name: "Virginia Creeper",
    latin: "Parthenocissus quinquefolia",
    habit: VineHabit::Both,
    size: 0.088,
    gap: 0.085,
    petiole: 0.85,
    stem: 0.0024,
    bark: 0x8a5140,
    fingers: 5,
    outline: &OVAL,
    ribs: 7,
    teeth: 0.02,
    widen: 1.2,
    leaf: 0x44742f,
    vein: 0x8fac5d,
    rib: 0.4,
    young: 0xa86a3e,
    ..USUAL
};
const CREEPING_JENNY: VineTraits = VineTraits {
    name: "Creeping Jenny",
    latin: "Lysimachia nummularia",
    size: 0.024,
    gap: 0.017,
    petiole: 0.14,
    pair: true,
    stem: 0.0011,
    bark: 0x93a546,
    outline: &COIN,
    ribs: 3,
    leaf: 0x8bb02c,
    vein: 0xc4d466,
    young: 0xd3e052,
    roughness: 0.62,
    flower: Some(VineFlower {
        form: FlowerForm::Cup,
        size: 0.022,
        count: 1,
        eye: None,
        bloom: 0.05,
    }),
    ..USUAL
};
const GOLDEN_POTHOS: VineTraits = VineTraits {
    name: "Golden Pothos",
    latin: "Epipremnum aureum",
    habit: VineHabit::Both,
    size: 0.115,
    gap: 0.07,
    petiole: 0.6,
    stem: 0.0032,
    bark: 0x7f9c45,
    outline: &HEART,
    ribs: 6,
    leaf: 0x4b8a2f,
    vein: 0x7fae4c,
    rib: 0.2,
    splash: Some(0xe0dc7c),
    young: 0xb9d062,
    roughness: 0.36,
    ..USUAL
};
const STAR_JASMINE: VineTraits = VineTraits {
    name: "Star Jasmine",
    latin: "Trachelospermum jasminoides",
    habit: VineHabit::Both,
    size: 0.062,
    gap: 0.045,
    petiole: 0.12,
    pair: true,
    stem: 0.002,
    bark: 0x7d5f42,
    droop: 0.8,
    outline: &OVAL,
    ribs: 6,
    leaf: 0x2c5a26,
    vein: 0x7f9e5c,
    rib: 0.45,
    roughness: 0.38,
    flower: Some(VineFlower {
        form: FlowerForm::Pinwheel,
        size: 0.026,
        count: 5,
        eye: Some(0xe9cf6e),
        bloom: 0.3,
    }),
    ..USUAL
};
const BOUGAINVILLEA: VineTraits = VineTraits {
    name: "Bougainvillea",
    latin: "Bougainvillea glabra",
    size: 0.056,
    gap: 0.038,
    petiole: 0.25,
    droop: 0.42,
    stem: 0.0028,
    bark: 0x7b6044,
    flower: Some(VineFlower {
        form: FlowerForm::Bracts,
        size: 0.036,
        count: 3,
        eye: None,
        bloom: 0.75,
    }),
    ..USUAL
};
const TRAILING_PETUNIA: VineTraits = VineTraits {
    name: "Trailing Petunia",
    latin: "Petunia × atkinsiana",
    size: 0.044,
    gap: 0.028,
    petiole: 0.12,
    droop: 0.75,
    stem: 0.002,
    bark: 0x8ba155,
    roughness: 0.8,
    ribs: 4,
    leaf: 0x6a9440,
    vein: 0x9dba6a,
    flower: Some(VineFlower {
        form: FlowerForm::Trumpet,
        size: 0.058,
        count: 1,
        eye: Some(0x5d1048),
        bloom: 0.5,
    }),
    ..USUAL
};
const IVY_GERANIUM: VineTraits = VineTraits {
    name: "Ivy Geranium",
    latin: "Pelargonium peltatum",
    size: 0.052,
    gap: 0.04,
    petiole: 0.9,
    droop: 0.8,
    stem: 0.0026,
    bark: 0x8a9a55,
    outline: &PELARGONIUM,
    lobes: &[[0.44, 0.78], [0.51, 0.44]],
    ribs: 2,
    leaf: 0x4f8737,
    vein: 0x93b566,
    roughness: 0.4,
    flower: Some(VineFlower {
        form: FlowerForm::Petals,
        size: 0.034,
        count: 8,
        eye: Some(0xa81f57),
        bloom: 0.2,
    }),
    ..USUAL
};

impl VinePlant {
    /// Every plant, in the order of their settings in
    /// [`VineMix`](super::VineMix).
    pub const ALL: [Self; 10] = [
        Self::EnglishIvy,
        Self::VariegatedIvy,
        Self::BostonIvy,
        Self::VirginiaCreeper,
        Self::CreepingJenny,
        Self::GoldenPothos,
        Self::StarJasmine,
        Self::Bougainvillea,
        Self::TrailingPetunia,
        Self::IvyGeranium,
    ];

    /// The name of the plant's settings in a recipe, such as `english_ivy`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::EnglishIvy => "english_ivy",
            Self::VariegatedIvy => "variegated_ivy",
            Self::BostonIvy => "boston_ivy",
            Self::VirginiaCreeper => "virginia_creeper",
            Self::CreepingJenny => "creeping_jenny",
            Self::GoldenPothos => "golden_pothos",
            Self::StarJasmine => "star_jasmine",
            Self::Bougainvillea => "bougainvillea",
            Self::TrailingPetunia => "trailing_petunia",
            Self::IvyGeranium => "ivy_geranium",
        }
    }

    /// What the plant looks like.
    #[must_use]
    pub const fn traits(self) -> &'static VineTraits {
        match self {
            Self::EnglishIvy => &ENGLISH_IVY,
            Self::VariegatedIvy => &VARIEGATED_IVY,
            Self::BostonIvy => &BOSTON_IVY,
            Self::VirginiaCreeper => &VIRGINIA_CREEPER,
            Self::CreepingJenny => &CREEPING_JENNY,
            Self::GoldenPothos => &GOLDEN_POTHOS,
            Self::StarJasmine => &STAR_JASMINE,
            Self::Bougainvillea => &BOUGAINVILLEA,
            Self::TrailingPetunia => &TRAILING_PETUNIA,
            Self::IvyGeranium => &IVY_GERANIUM,
        }
    }
}
