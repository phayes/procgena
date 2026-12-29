//! Twiglets: small twigs with leaves of their own that grow along the shoots of trees with
//! many small leaves, such as evergreen oaks, birches and gums. `flora_sprig_twiglets.wesl`
//! models them.
use super::woody::{Drawn, drawn};
use procgena_flora::Settings;

/// How the leaves of a twiglet are arranged. The values match the constants in
/// `flora_sprig_twiglets.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(super) enum Style {
    /// Adult gum leaves that dangle side by side from a few wiry stems.
    Hanging = 1,
    /// Short side stems, left and right in turn, with a leaf at each tip.
    Alternate = 2,
    /// Narrow leaves that stand clear of four stems, as on paperbarks.
    Brush = 3,
    /// Two flat rows of leaves along every side stem, as on southern beeches.
    Ranks = 4,
    /// Leaves crowded round the ends of the side stems.
    Whorls = 5,
    /// Pairs of needles or scales along a single stem, as on rosemary and heathers.
    Needles = 6,
    /// Rows of needles along every one of many side stems, which sweep up towards the tip, as
    /// on kanuka.
    Plume = 7,
}

/// The shape and number of a plant's twiglets. Lengths on a twiglet are fractions of its
/// own length.
#[derive(Clone, Copy, Debug)]
pub(super) struct Twiglet {
    pub style: Style,
    /// Share of a shoot's leaves that are twiglets instead.
    pub chance: f64,
    /// Length of a twiglet compared with `blade_length` of the plant.
    pub span: f64,
    /// Length of a twiglet's leaves.
    pub leaf: f64,
    /// Half the width of those leaves, compared with their length.
    pub width: f64,
    /// Number of side stems, or of pairs of them where they grow in pairs. For `Needles`,
    /// the number of pairs of needles.
    pub forks: u32,
    /// Angle between a side stem and the main one.
    pub angle: f64,
    /// Space between leaves, in leaf lengths. For `Needles`, the height where the pairs
    /// end and a tuft begins.
    pub gap: f64,
    /// Angle between a leaf and its stem.
    pub turn: f64,
    /// Whether side stems and leaves grow in pairs.
    pub paired: bool,
    /// Limits on the number of leaves and stems.
    pub leaves: u32,
    pub stems: u32,
}

// Half the width of a twiglet: `HALF_WIDTH` in the shader.
const HALF_WIDTH: f64 = 0.42;

impl Twiglet {
    /// The twiglets of the plant, or `None` if all its leaves grow on the shoots themselves.
    pub fn of(p: &Settings) -> Option<Self> {
        let f = p.foliage;
        if p.donor() != p.species || p.leaf_form != "native" {
            return None;
        }
        let number = |key: &str| f[key].as_f64();
        let width = p.width();
        let base = Self {
            style: Style::Alternate,
            chance: 0.62,
            span: 1.,
            leaf: 1.,
            width,
            forks: 0,
            angle: 0.95,
            gap: 0.62,
            turn: 0.95,
            paired: false,
            leaves: 0,
            stems: 0,
        };

        let sprig = &f["sprig"];
        let conifer = matches!(p.shape.as_str(), "needle" | "pine" | "scale");
        let needled = f["needled"] == true || f["scales"] == true;
        let twiglet = if needled && !conifer {
            Self::needles(p, base)
        } else if drawn(p) == Some(Drawn::Kanuka) {
            Self {
                style: Style::Plume,
                chance: 1.,
                span: 10.,
                leaf: 0.042,
                width: 0.13,
                forks: 12,
                gap: 0.6,
                turn: 0.79,
                paired: true,
                ..base
            }
        } else if let Some(twigs) = number("twigs").filter(|_| sprig.is_object()) {
            let set = |key: &str, default| sprig[key].as_f64().unwrap_or(default);
            let whorls = sprig["style"] == "whorl";
            Self {
                style: if whorls { Style::Whorls } else { Style::Ranks },
                chance: 0.86,
                span: set("span", twigs),
                leaf: 1. / twigs,
                forks: set("forks", 7.) as u32,
                angle: set("angle", 0.95),
                gap: set("gap", 0.62),
                turn: set("turn", 0.95),
                paired: sprig["opposite"] == true,
                ..base
            }
        } else if let Some(twigs) = number("twigs") {
            let brush = f["brush"] == true;
            // Slimmer leaves leave room for more stems.
            let slim = (0.3 / width.max(0.05)).min(1.);
            Self {
                style: if brush {
                    Style::Brush
                } else {
                    Style::Alternate
                },
                chance: if brush { 1. } else { 0.62 },
                span: twigs,
                leaf: 1. / twigs,
                forks: if brush {
                    3
                } else {
                    (1.15 * slim.powf(0.45) * twigs).round() as u32
                },
                ..base
            }
        } else {
            let adult = number("adultLength")?;
            // Broad blades need a longer twiglet. A few of them on a short one would look
            // like a single lobed leaf.
            let height = p.host["settings"]["height"].as_f64().unwrap_or(1.);
            let broad = ((f["width"].as_f64().unwrap_or(0.) - 0.11) * 14.).clamp(0., 1.);
            let scale = ((0.29 + 0.07 * broad) * (height / adult).sqrt())
                .max(1.8 + 1.4 * broad)
                .min(6.);
            let total = (0.27 - 0.09 * broad) * scale * scale / width.max(0.1);
            Self {
                style: Style::Hanging,
                chance: (p.height / 45.).min(0.65),
                span: scale,
                leaf: 1. / scale,
                forks: (1. + 0.8 * scale).round().max(2.) as u32,
                angle: 1. - 0.42 * broad,
                leaves: total.round().clamp(7., 64.) as u32,
                ..base
            }
        };
        Some(twiglet.counted(width))
    }

    // A whole leafy shoot in place of each leaf, with short needles or tiny scales.
    fn needles(p: &Settings, base: Self) -> Self {
        let set = |key: &str, default| p.foliage[key].as_f64().unwrap_or(default);
        let scales = p.foliage["scales"] == true;
        let rise = set("rise", 0.32);
        let pairs = set(if scales { "rows" } else { "pairs" }, 15.);

        // Needles rise by `rise` card halves for each one that they reach out.
        let out = 0.79 * base.width;
        let up = 0.79 * rise;
        let leaf = out.hypot(up);
        let top = if scales { 0.95 } else { 1. - 0.96 * rise };
        let half = if scales {
            0.3
        } else {
            let pitch = (top - 0.065) / pairs;
            (0.37 * set("thin", 1.) * pitch * out / (leaf * leaf)).max(0.035)
        };
        Self {
            style: Style::Needles,
            chance: 1.,
            leaf,
            width: half,
            forks: pairs as u32,
            gap: top,
            turn: out.atan2(up),
            ..base
        }
    }

    // Fills in the limits on the number of leaves and stems.
    fn counted(self, width: f64) -> Self {
        let Self { leaf, forks, .. } = self;
        let room = HALF_WIDTH;
        let sides = f64::from(forks);
        let (leaves, stems) = match self.style {
            // Each stem is bent in the middle, and rounds its leaves up to one or two more.
            Style::Hanging => (self.leaves + 2 * (forks + 1), 2 * (forks + 1)),
            Style::Alternate => {
                let slim = (0.3 / width.max(0.05)).min(1.);
                let along = |i: u32| {
                    let t = f64::from(i) / sides.max(1.);
                    let reach = ((room - 0.86 * leaf) * (1. - 0.72 * t)).max(0.35 * leaf);
                    let long = reach * 1.45;
                    (long * (1.5 + 0.8 * slim) / leaf).round().max(1.) as u32 + 1
                };
                (1 + (0..forks).map(along).sum::<u32>(), forks + 1)
            }
            Style::Brush => {
                let side = (room - 0.62 * leaf) * 2.02;
                let main = 1. - 0.9 * leaf;
                let count = |long: f64| (long / (0.21 * leaf)).ceil().max(1.) as u32;
                (count(main) + 3 * count(side), 4)
            }
            Style::Ranks => {
                let pairs = if self.paired { 2. } else { 1. };
                let step = leaf * self.gap * if self.paired { 1.7 } else { 1. };
                let row = |long: f64, from: f64| {
                    ((long * (1. - from) / step).round().max(1.) * pairs) as u32 + 1
                };
                let along = |i: u32| {
                    let t = 0.03 + 0.86 * f64::from(i) / sides.max(1.);
                    let wide = (room - 0.5 * leaf)
                        * (0.95 + 1.6 * t).min(1.)
                        * (1. - t.powf(1.7)).powf(0.8);
                    pairs as u32 * row(1.32 * (1.02 * wide).max(0.5 * leaf), 0.12)
                };
                let rows = (0..forks).map(along).sum::<u32>();
                (rows + row(1. - 0.85 * leaf, 0.3), 1 + forks * pairs as u32)
            }
            Style::Whorls => (7 * forks + 6, forks + 1),
            Style::Needles => (3 * forks + 5, 1),
            Style::Plume => {
                // Two rows on every stem, and a needle at its tip. Side stems are bent in the
                // middle, and up to 1.21 times as long as usual.
                let row = |long: f64| 2 * (long / (self.gap * leaf)).ceil() as u32 + 1;
                let along = |i: u32| row(1.21 * (0.4 - 0.021 * f64::from(i)));
                ((1..=forks).map(along).sum::<u32>() + row(1.), 2 * forks + 1)
            }
        };
        Self {
            leaves,
            stems,
            ..self
        }
    }

    /// The words that describe twiglets to the shaders: the fields of `Wood` in
    /// `flora_form.wesl` that start with `twig_`, up to `twig_stems`.
    pub fn words(twiglet: Option<Self>) -> [u32; 12] {
        let bits = |v: f64| (v as f32).to_bits();
        twiglet.map_or([0; 12], |t| {
            [
                t.style as u32,
                bits(t.chance),
                bits(t.span),
                bits(t.leaf),
                bits(t.width),
                t.forks,
                bits(t.angle),
                bits(t.gap),
                bits(t.turn),
                u32::from(t.paired),
                t.leaves,
                t.stems,
            ]
        })
    }
}
