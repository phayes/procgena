//! Tree ferns whose fronds bend in a planned arc, with the dead fronds, bare midribs, broken
//! stalks and curled young fronds around their stems. `flora_tree_ferns.wesl` grows them.
use procgena_flora::{Settings, srgb};
use serde_json::Value;

/// How the radius of a trunk changes with the height `t` along it (0 to 1), as a multiple of
/// the plant's trunk radius:
/// `middle + foot * (1 - t)^foot_power + top * t^top_power + wave * sin(rate * t + phase) * (1 - fade * t)`.
struct Bole {
    middle: f32,
    foot: f32,
    foot_power: f32,
    top: f32,
    top_power: f32,
    wave: f32,
    rate: f32,
    phase: f32,
    fade: f32,
}

const SMOOTH: Bole = Bole {
    middle: 0.9,
    foot: 0.35,
    foot_power: 8.,
    top: 0.25,
    top_power: 9.,
    wave: 0.,
    rate: 0.,
    phase: 0.,
    fade: 0.,
};

fn bole(species: &str) -> Bole {
    match species {
        "Mamaku" => Bole {
            middle: 0.86,
            foot: 0.75,
            foot_power: 9.,
            top: 0.42,
            top_power: 14.,
            wave: 0.12,
            rate: 8.,
            phase: std::f32::consts::FRAC_PI_2,
            fade: 1.,
        },
        "Whekī-ponga" => Bole {
            middle: 0.92,
            foot: 0.3,
            foot_power: 4.,
            top: -0.42,
            top_power: 12.,
            wave: 0.06,
            rate: 9.,
            ..SMOOTH
        },
        "Kātote" => Bole {
            foot: 0.5,
            foot_power: 7.,
            top: 0.2,
            top_power: 8.,
            ..SMOOTH
        },
        _ => SMOOTH,
    }
}

/// How many of each part grow on every stem of a tree fern.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Parts {
    /// Dead fronds that hang along the trunk.
    pub dead: u32,
    /// Midribs of older dead fronds, without leaflets.
    pub ribs: u32,
    /// Broken stalks.
    pub stubs: u32,
    /// Young fronds that are still curled up.
    pub croziers: u32,
}

impl Parts {
    /// The parts of the plant `p`, or `None` if it isn't one of these tree ferns.
    pub fn of(p: &Settings) -> Option<Self> {
        let form = &p.host["frond"];
        let koru = form["koru"].as_array()?;
        let count = |key: &str| form[key].as_u64().unwrap_or(0) as u32;
        Some(Self {
            dead: count("dead"),
            ribs: count("ribs"),
            stubs: count("stubs"),
            croziers: koru[0].as_u64().unwrap_or(0) as u32,
        })
    }

    /// How many axes the parts of one stem take: one for each part.
    pub fn axes(self) -> u32 {
        self.dead + self.ribs + self.stubs + self.croziers
    }
}

/// Number of stems: the full trunks that the recipe asks for, or else the species' own stems.
pub(super) fn stems(p: &Settings) -> u32 {
    if p.stems > 1 {
        return p.stems;
    }
    p.host["frond"]["canes"].as_u64().unwrap_or(1) as u32
}

/// Pairs of leaflets on each living frond and on each dead one.
pub(super) fn pairs(p: &Settings) -> [u32; 2] {
    let full = p.host["frond"]["pairs"].as_f64().unwrap_or(0.);
    [1., 0.74].map(|share| {
        if p.density > 0. {
            (full * share * p.density).round().max(2.) as u32
        } else {
            0
        }
    })
}

// Linear colour `hex` divided by the linear colour `map` of the bark texture.
fn over(hex: &str, map: &str) -> [f32; 3] {
    let linear = |hex: &str| {
        srgb(hex).map(|v| {
            if v < 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    let (colour, map) = (linear(hex), linear(map));
    std::array::from_fn(|i| (colour[i] / map[i].max(0.012)) as f32)
}

/// The words of `TreeFern` in `flora_form.wesl`, all 0 for other plants.
pub(super) fn words(p: &Settings) -> [u32; 57] {
    let mut words = [0; 57];
    let Some(parts) = Parts::of(p) else {
        return words;
    };
    let form = &p.host["frond"];
    let n = |v: &Value, fallback: f64| v.as_f64().unwrap_or(fallback) as f32;
    let field = |key: &str| n(&form[key], 0.);
    let list = |key: &str, i: usize| n(&form[key][i], 0.);
    let [live, dead] = pairs(p);

    let counts = [
        1,
        parts.dead,
        parts.ribs,
        parts.stubs,
        parts.croziers,
        live,
        dead,
        u32::from(form["narrow"] == true),
        u32::from(form["rough"] == true),
    ];
    let bole = bole(&p.species);
    let numbers = [
        n(&form["size"], 1.),
        n(&form["reach"], 1.),
        field("frond"),
        field("stalk"),
        field("bare"),
        field("pinna"),
        list("sweep", 0),
        list("sweep", 1),
        field("hang"),
        list("old", 0),
        list("old", 1),
        list("young", 0),
        list("young", 1),
        field("bend"),
        n(&form["erect"], 1.15),
        field("deadLength"),
        field("ribLength"),
        field("stubLength"),
        list("koru", 1),
        list("koru", 2),
        list("koru", 3),
        bole.middle,
        bole.foot,
        bole.foot_power,
        bole.top,
        bole.top_power,
        bole.wave,
        bole.rate,
        bole.phase,
        bole.fade,
    ];

    let wood = form["wood"].as_str().unwrap_or("#ffffff");
    let stalk = form["tint"][0].as_str().unwrap_or(wood);
    let colours = [
        form["trunkColour"].as_str().unwrap_or(wood),
        stalk,
        form["tint"][1].as_str().unwrap_or(wood),
        form["dry"].as_str().unwrap_or(wood),
        if form["rough"] == true {
            "#6b4a30"
        } else {
            stalk
        },
        form["koru"][4].as_str().unwrap_or(wood),
    ];
    let tints = colours.into_iter().flat_map(|hex| over(hex, wood));

    let all = counts
        .into_iter()
        .chain(numbers.into_iter().chain(tints).map(f32::to_bits));
    for (word, value) in words.iter_mut().zip(all) {
        *word = value;
    }
    words
}

/// The words of `Crownshaft` in `flora_form.wesl`, all 0 for plants without one.
pub(super) fn shaft_words(p: &Settings) -> [u32; 6] {
    let shaft = &p.host["frond"]["shaft"];
    let n = |v: &Value| v.as_f64().unwrap_or(0.) as f32;
    [
        n(&shaft["from"]),
        n(&shaft["swell"]),
        n(&shaft["top"]),
        n(&shaft["colour"][0]),
        n(&shaft["colour"][1]),
        n(&shaft["colour"][2]),
    ]
    .map(f32::to_bits)
}
