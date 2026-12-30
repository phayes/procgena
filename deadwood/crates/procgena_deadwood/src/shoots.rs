//! The leafy shoots, ferns and shelf fungi that grow on dead wood: how each kind of
//! [`LeafOptions::texture`](crate::LeafOptions::texture) forks and what its leaves look like.

use crate::colour::linear_from_hex;

/// Every kind of leaf, by the name used in
/// [`LeafOptions::texture`](crate::LeafOptions::texture).
///
/// Most are leafy shoots of a tree or shrub, some in the colours of autumn or already dead.
/// `"bare_twig_1"` and `"bare_twig_2"` have no leaves. `"fern"` grows tufts of fronds, and
/// `"shelf_fungus"` grows tiers of half-round caps that stick out of the wood.
pub const LEAF_KINDS: [&str; 24] = [
    "aspen_autumn",
    "european_aspen",
    "bigtooth_aspen",
    "alder_buckthorn",
    "smoke_bush",
    "field_maple_autumn",
    "bamboo",
    "fir",
    "white_pine",
    "arborvitae_autumn",
    "birch_autumn",
    "larch",
    "black_locust",
    "olive",
    "cotoneaster",
    "bare_twig_1",
    "bare_twig_2",
    "white_oak_autumn",
    "white_oak",
    "white_oak_dead",
    "cedar",
    "maple",
    "fern",
    "shelf_fungus",
];

/// The kind that grows level out of the sides of the wood, whatever the other settings say.
pub(crate) const SHELF_FUNGUS: &str = "shelf_fungus";

/// Vertices and triangles of one cap of a shelf fungus: `BRACKET_POINTS` and
/// `BRACKET_TRIANGLES` in `shaders/bracket.wesl`.
const BRACKET: [u32; 2] = [240, 392];
/// Vertices and triangles of each twig, without its leaves: `STEM_POINTS` and
/// `STEM_TRIANGLES` in `shaders/sprout.wesl`.
const STEM: [u32; 2] = [16, 18];

/// How the twigs of a shoot grow. The values match `habit` in `shaders/sprout.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Habit {
    /// A main twig with others that fork from it.
    Shoot = 0,
    /// Stems that all rise from one point and arch over.
    Tuft = 1,
    /// Caps of a fungus.
    Bracket = 2,
}

/// The shape and colours of one kind of shoot. Lengths are fractions of its height, and those
/// of a leaf's outline are fractions of the leaf.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Form {
    habit: Habit,
    /// Twigs, with the main one, and how many of them fork from the main one. The others fork
    /// from those.
    twigs: u32,
    forks: u32,
    /// Leaves on each twig. With an odd number, the last one is at its tip.
    leaves: u32,
    /// Radians between a twig and the one it forks from. For a tuft, between the outermost
    /// stem and the middle.
    angle: f32,
    /// Length of a fork as a fraction of the twig it grows from.
    reach: f32,
    /// Length of the main twig.
    height: f32,
    /// How far up a twig its first fork is. For a tuft, how much its stems arch.
    first: f32,
    /// How far up each twig its leaves start.
    start: f32,
    /// How irregular the leaves are, from 0 to 1.
    loose: f32,
    /// Radians that each pair of twigs is turned from the last.
    twist: f32,
    /// Length of a leaf, half of its width as a fraction of that, and its stalk.
    leaf: f32,
    width: f32,
    stalk: f32,
    /// Radius of the main twig at its foot.
    radius: f32,
    /// How far leaves point along the twig: 0 for straight out to the side, 1 for halfway.
    forward: f32,
    /// How much the tip of a leaf hangs.
    droop: f32,
    /// How much shorter the leaves near the ends of a twig are, from 0 to 1.
    slender: f32,
    /// Radians that each pair of leaves is turned from the last. 0 puts all in one plane.
    turn: f32,
    /// The darker and the paler leaves, the bark, and the fruit, as CSS hex strings.
    dark: &'static str,
    pale: &'static str,
    bark: &'static str,
    fruit: &'static str,
    /// Share of the leaves that are a fruit instead.
    fruits: f32,
    /// The right half of a leaf's edge, from beside the stalk to the tip at (0, 1), in up to 12
    /// points. Half of the leaf's width is 1.
    outline: &'static [[f32; 2]],
}

const RIGHT_ANGLE: f32 = std::f32::consts::FRAC_PI_2;
/// The angle between leaves that spiral up a twig.
const SPIRAL: f32 = 2.399_96;

const OVAL: &[[f32; 2]] = &[
    [0.45, 0.04],
    [0.9, 0.24],
    [1.0, 0.45],
    [0.78, 0.7],
    [0.36, 0.9],
    [0.0, 1.0],
];
// Widest beyond the middle.
const OBOVATE: &[[f32; 2]] = &[
    [0.2, 0.05],
    [0.62, 0.3],
    [1.0, 0.62],
    [0.86, 0.84],
    [0.4, 0.96],
    [0.0, 1.0],
];
// Nearly round, with a short tip and blunt teeth.
const ROUND: &[[f32; 2]] = &[
    [0.4, -0.04],
    [0.86, 0.1],
    [0.84, 0.22],
    [1.0, 0.36],
    [0.88, 0.52],
    [0.8, 0.7],
    [0.42, 0.84],
    [0.0, 1.0],
];
const HEART: &[[f32; 2]] = &[
    [0.55, -0.08],
    [0.94, 0.08],
    [1.0, 0.3],
    [0.8, 0.56],
    [0.36, 0.82],
    [0.0, 1.0],
];
const DIAMOND: &[[f32; 2]] = &[
    [0.35, 0.03],
    [1.0, 0.3],
    [0.72, 0.52],
    [0.3, 0.8],
    [0.0, 1.0],
];
const LANCE: &[[f32; 2]] = &[[0.45, 0.03], [1.0, 0.25], [0.72, 0.62], [0.0, 1.0]];
const NEEDLE: &[[f32; 2]] = &[[1.0, 0.12], [0.0, 1.0]];
// Rounded lobes with deep gaps between them.
const OAK: &[[f32; 2]] = &[
    [0.12, 0.05],
    [0.5, 0.2],
    [0.54, 0.3],
    [0.2, 0.34],
    [0.86, 0.5],
    [0.9, 0.62],
    [0.27, 0.58],
    [0.88, 0.76],
    [0.82, 0.88],
    [0.3, 0.8],
    [0.32, 0.97],
    [0.0, 1.0],
];
const MAPLE: &[[f32; 2]] = &[
    [0.11, -0.12],
    [0.66, -0.07],
    [0.49, 0.12],
    [1.0, 0.42],
    [0.63, 0.48],
    [0.29, 0.42],
    [0.3, 0.7],
    [0.0, 1.0],
];
// A flat spray of scales, like a small feather.
const SCALES: &[[f32; 2]] = &[
    [0.16, 0.1],
    [0.9, 0.34],
    [0.2, 0.34],
    [1.0, 0.6],
    [0.18, 0.58],
    [0.7, 0.84],
    [0.14, 0.8],
    [0.0, 1.0],
];
// A leaflet of a fern, with an ear beside the stem and a few teeth.
const PINNA: &[[f32; 2]] = &[
    [1.25, 0.02],
    [0.9, 0.22],
    [1.0, 0.34],
    [0.66, 0.66],
    [0.0, 1.0],
];

/// A maple seedling. The other kinds change what sets them apart.
const SHOOT: Form = Form {
    habit: Habit::Shoot,
    twigs: 5,
    forks: 4,
    leaves: 5,
    angle: 0.8,
    reach: 0.6,
    height: 0.8,
    first: 0.3,
    start: 0.4,
    loose: 1.0,
    twist: RIGHT_ANGLE,
    leaf: 0.21,
    width: 0.7,
    stalk: 0.07,
    radius: 0.011,
    forward: 0.6,
    droop: 0.22,
    slender: 0.0,
    turn: RIGHT_ANGLE,
    dark: "#5c8a37",
    pale: "#95be59",
    bark: "#6b5a41",
    fruit: "#b3202a",
    fruits: 0.0,
    outline: MAPLE,
};

/// Flat sprays of scales on a cedar or an arborvitae.
const SCALY: Form = Form {
    twigs: 13,
    forks: 6,
    leaves: 9,
    angle: 0.75,
    reach: 0.62,
    start: 0.12,
    leaf: 0.17,
    width: 0.3,
    stalk: 0.0,
    radius: 0.01,
    forward: 1.1,
    droop: 0.1,
    slender: 0.35,
    turn: 0.0,
    loose: 0.55,
    outline: SCALES,
    ..SHOOT
};

/// Side twigs set all around with short needles.
const NEEDLES: Form = Form {
    twigs: 13,
    forks: 8,
    leaves: 95,
    angle: 0.9,
    reach: 0.55,
    height: 0.95,
    first: 0.2,
    start: 0.02,
    leaf: 0.062,
    width: 0.09,
    stalk: 0.0,
    radius: 0.012,
    forward: 0.7,
    droop: 0.0,
    turn: SPIRAL,
    loose: 0.5,
    outline: NEEDLE,
    ..SHOOT
};

const WHITE_OAK: Form = Form {
    twigs: 6,
    forks: 5,
    leaves: 7,
    leaf: 0.25,
    width: 0.31,
    stalk: 0.03,
    dark: "#4a5a1c",
    pale: "#7d8f3a",
    bark: "#7a6a55",
    droop: 0.16,
    turn: SPIRAL,
    outline: OAK,
    ..SHOOT
};

const BARE: Form = Form {
    twigs: 25,
    forks: 6,
    leaves: 0,
    angle: 0.85,
    reach: 0.6,
    height: 0.95,
    first: 0.22,
    radius: 0.012,
    bark: "#4a4238",
    ..SHOOT
};

impl Form {
    /// The shape of `kind`, or that of a maple seedling if it isn't one of [`LEAF_KINDS`].
    pub fn of(kind: &str) -> Self {
        match kind {
            "aspen_autumn" => Self {
                twigs: 6,
                forks: 5,
                leaves: 7,
                leaf: 0.13,
                width: 0.5,
                stalk: 0.05,
                dark: "#a8830f",
                pale: "#e0bb32",
                bark: "#8a7a5a",
                turn: SPIRAL,
                outline: HEART,
                ..SHOOT
            },
            "european_aspen" => Self {
                twigs: 6,
                forks: 5,
                leaves: 7,
                leaf: 0.15,
                width: 0.53,
                stalk: 0.06,
                dark: "#4c6222",
                pale: "#83964a",
                turn: SPIRAL,
                outline: ROUND,
                ..SHOOT
            },
            "bigtooth_aspen" => Self {
                twigs: 5,
                leaves: 5,
                leaf: 0.25,
                width: 0.47,
                stalk: 0.07,
                dark: "#33411b",
                pale: "#66783a",
                turn: SPIRAL,
                outline: ROUND,
                ..SHOOT
            },
            "alder_buckthorn" => Self {
                twigs: 9,
                forks: 5,
                leaves: 7,
                leaf: 0.12,
                width: 0.27,
                stalk: 0.02,
                dark: "#8a4c12",
                pale: "#c68a32",
                bark: "#4d3a2c",
                fruit: "#1c1418",
                fruits: 0.05,
                turn: SPIRAL,
                outline: OBOVATE,
                ..SHOOT
            },
            "smoke_bush" => Self {
                twigs: 6,
                forks: 5,
                leaves: 8,
                leaf: 0.17,
                width: 0.34,
                stalk: 0.05,
                dark: "#53202c",
                pale: "#a8666a",
                bark: "#6e4a3c",
                turn: SPIRAL,
                outline: OVAL,
                ..SHOOT
            },
            "field_maple_autumn" => Self {
                twigs: 9,
                forks: 6,
                leaves: 5,
                leaf: 0.15,
                stalk: 0.05,
                dark: "#6b3f12",
                pale: "#b0803a",
                ..SHOOT
            },
            "bamboo" => Self {
                habit: Habit::Tuft,
                twigs: 9,
                leaves: 11,
                angle: 0.8,
                height: 0.9,
                first: 0.06,
                start: 0.38,
                leaf: 0.27,
                width: 0.085,
                stalk: 0.0,
                radius: 0.007,
                forward: 0.9,
                droop: 0.3,
                turn: 0.5,
                dark: "#2c4a16",
                pale: "#5d8030",
                bark: "#6d7a35",
                outline: LANCE,
                ..SHOOT
            },
            "fir" => Self {
                dark: "#24341c",
                pale: "#4d6440",
                bark: "#5f5040",
                width: 0.12,
                ..NEEDLES
            },
            "white_pine" => Self {
                twigs: 9,
                forks: 8,
                leaves: 111,
                leaf: 0.18,
                width: 0.018,
                start: 0.3,
                forward: 1.3,
                dark: "#31462f",
                pale: "#66806a",
                bark: "#6a5644",
                droop: 0.08,
                ..NEEDLES
            },
            "arborvitae_autumn" => Self {
                dark: "#6b3518",
                pale: "#a8703c",
                bark: "#5a3a26",
                ..SCALY
            },
            "birch_autumn" => Self {
                twigs: 16,
                forks: 5,
                leaves: 6,
                height: 0.95,
                reach: 0.62,
                angle: 0.55,
                leaf: 0.065,
                width: 0.36,
                stalk: 0.025,
                radius: 0.009,
                dark: "#a8761e",
                pale: "#dab53c",
                bark: "#6a4a38",
                turn: SPIRAL,
                outline: DIAMOND,
                ..SHOOT
            },
            "larch" => Self {
                leaves: 85,
                angle: 0.7,
                leaf: 0.085,
                width: 0.05,
                dark: "#597a30",
                pale: "#94ab55",
                bark: "#9a8250",
                ..NEEDLES
            },
            "black_locust" => Self {
                twigs: 8,
                forks: 7,
                leaves: 17,
                angle: 1.0,
                reach: 0.55,
                height: 0.75,
                first: 0.15,
                start: 0.16,
                leaf: 0.075,
                width: 0.27,
                stalk: 0.006,
                radius: 0.009,
                forward: 0.25,
                droop: 0.1,
                loose: 0.35,
                turn: 0.0,
                dark: "#4c5e1e",
                pale: "#7a9038",
                bark: "#5e5030",
                outline: OVAL,
                ..SHOOT
            },
            "olive" => Self {
                twigs: 11,
                forks: 5,
                leaves: 13,
                angle: 0.55,
                reach: 0.65,
                height: 0.92,
                start: 0.15,
                leaf: 0.12,
                width: 0.12,
                stalk: 0.008,
                forward: 1.0,
                droop: 0.08,
                dark: "#3c5230",
                pale: "#7d8f6c",
                bark: "#8a7e6a",
                outline: LANCE,
                ..SHOOT
            },
            "cotoneaster" => Self {
                twigs: 11,
                forks: 6,
                leaves: 20,
                angle: 0.65,
                reach: 0.72,
                height: 0.95,
                first: 0.12,
                start: 0.08,
                leaf: 0.045,
                width: 0.4,
                stalk: 0.006,
                forward: 0.4,
                droop: 0.1,
                loose: 0.6,
                turn: 0.35,
                dark: "#2f3d1a",
                pale: "#5f7038",
                bark: "#4a3526",
                fruit: "#c01f22",
                fruits: 0.14,
                outline: OVAL,
                ..SHOOT
            },
            "bare_twig_1" => Self {
                twigs: 19,
                angle: 1.0,
                radius: 0.014,
                ..BARE
            },
            "bare_twig_2" => Self {
                bark: "#6a5a48",
                ..BARE
            },
            "white_oak_autumn" => Self {
                dark: "#7c2c1a",
                pale: "#d0702c",
                ..WHITE_OAK
            },
            "white_oak" => WHITE_OAK,
            "white_oak_dead" => Self {
                dark: "#4e3a26",
                pale: "#8f7454",
                droop: 0.3,
                ..WHITE_OAK
            },
            "cedar" => Self {
                dark: "#4f7a30",
                pale: "#8bad54",
                ..SCALY
            },
            "fern" => Self {
                habit: Habit::Tuft,
                twigs: 9,
                leaves: 33,
                angle: 1.25,
                height: 0.95,
                first: 0.13,
                start: 0.1,
                leaf: 0.17,
                width: 0.17,
                stalk: 0.0,
                radius: 0.007,
                forward: 0.25,
                droop: 0.12,
                slender: 0.9,
                turn: 0.0,
                loose: 0.25,
                dark: "#35591f",
                pale: "#6f9638",
                bark: "#5c5a2a",
                outline: PINNA,
                ..SHOOT
            },
            SHELF_FUNGUS => Self {
                habit: Habit::Bracket,
                twigs: 4,
                leaves: 0,
                dark: "#6a4428",
                pale: "#b98a58",
                bark: "#e6d8ba",
                ..SHOOT
            },
            _ => SHOOT,
        }
    }

    /// The same shoot with fewer, larger leaves, so that it has about `share` as many
    /// triangles. A shoot has only so few that it still looks like itself.
    pub fn plainer(self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        let fewer = |n: u32, least: u32| ((n as f32 * share).round() as u32).clamp(least.min(n), n);
        if self.habit == Habit::Bracket {
            return Self {
                twigs: fewer(self.twigs, 1),
                ..self
            };
        }
        // Keep as many twigs as leaves on each, and the leaf at the tip.
        let share = share.sqrt();
        let twigs =
            ((self.twigs as f32 * share).round() as u32).clamp(self.twigs.min(3), self.twigs);
        let mut leaves =
            ((self.leaves as f32 * share).round() as u32).clamp(self.leaves.min(3), self.leaves);
        if self.leaves % 2 == 1 {
            leaves |= 1;
        }
        let bare = self.leaves * self.twigs;
        let larger = if bare == 0 {
            1.0
        } else {
            (bare as f32 / (leaves * twigs) as f32).sqrt()
        };
        Self {
            twigs,
            forks: self.forks.min(twigs - 1).max(1),
            leaves,
            leaf: self.leaf * larger.min(1.8),
            ..self
        }
    }

    /// Vertices and triangles of the shoot: `sprout_size` in `shaders/sprout.wesl`.
    pub fn size(&self) -> [u32; 2] {
        if self.habit == Habit::Bracket {
            return BRACKET.map(|n| n * self.twigs);
        }
        // A leaf has a foot, a rim around it and perhaps a flat stalk of four points.
        let rim = 2 * self.outline.len() as u32 - 1;
        let stalk = u32::from(self.stalk > 0.0);
        let leaf = [1 + rim + 4 * stalk, rim - 1 + 2 * stalk];
        [0, 1].map(|i| self.twigs * (STEM[i] + self.leaves * leaf[i]))
    }

    /// The rows of the controls that the shaders read, tinted with the linear colour `tint`.
    pub fn words(&self, tint: [f32; 3]) -> [[f32; 4]; 15] {
        let colour = |hex: &str, w: f32| {
            let c = linear_from_hex(hex).expect("a colour in this file");
            [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], w]
        };
        // Points past the end of a short outline are never read.
        let point = |i: usize| self.outline.get(i).copied().unwrap_or([0.0, 1.0]);
        let edge = |i: usize| {
            let ([a, b], [c, d]) = (point(2 * i), point(2 * i + 1));
            [a, b, c, d]
        };
        [
            [
                self.twigs as f32,
                self.leaves as f32,
                self.outline.len() as f32,
                self.habit as u32 as f32,
            ],
            [self.angle, self.reach, self.height, self.first],
            [self.start, self.loose, self.forks as f32, self.twist],
            [self.leaf, self.width, self.stalk, self.radius],
            [self.forward, self.droop, self.slender, self.turn],
            colour(self.dark, 0.0),
            colour(self.pale, 0.0),
            colour(self.bark, 0.0),
            colour(self.fruit, self.fruits),
            edge(0),
            edge(1),
            edge(2),
            edge(3),
            edge(4),
            edge(5),
        ]
    }
}
