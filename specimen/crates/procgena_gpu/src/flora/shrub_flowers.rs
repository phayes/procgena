//! How large the flowers and fruit of a shrub are and how many it bears, from the
//! measurements in `profiles.json`.
use super::woody::{bell_spike, shrub_bloom, wand};
use crate::flora_maps::{Blossom, Form, Truss, blossom, flower};
use procgena_flora::Settings;
use serde_json::Value;

/// Length in metres that a shrub shows for each measured centimetre. Flowers are drawn a
/// little larger than life, so that they still show from a few steps away.
const PER_CENTIMETRE: f64 = 0.0122;
/// Share of a shrub's shoots that reach the outside of the crown, where flowers open.
const OUTER_SHARE: f64 = 0.42;
/// The most flowers in one narrow spike.
const FULLEST: u32 = 60;
/// The least girth of a spike. Flowers of thinner ones would be too small to see.
const SLIMMEST: f64 = 0.4;

/// The measured flowers or fruit of a shrub. `flora_buds.wesl` and `flora_clusters.wesl` use
/// these numbers.
pub(super) struct Measured {
    /// Replaces the scale of the shrub's flowers.
    pub scale: f64,
    /// Replaces the scale of its berries, beside that of its flowers.
    pub fruit: f64,
    /// Width of a head of flowers, relative to that of a layout with the same length.
    pub girth: f64,
    /// Chance that flowers open on a shoot at the outside of the crown.
    pub odds: f64,
    /// For each shoot whose flowers open, the models of lone flowers or the number of heads.
    pub flowers: u32,
    /// Whether each flower grows on its own from the shoot.
    pub lone: bool,
    /// Whether flowers grow all along the shoot instead of at its end.
    pub along: bool,
    /// Whether flowers also open inside the crown.
    pub even: bool,
    // The layout of the flowers, one of those that `shrub_bloom` lists.
    layout: u32,
}

impl Measured {
    /// The measurements of the shrub's flowers or fruit, or `None` if none are known. Then its
    /// layout has sizes and chances of its own.
    pub fn of(p: &Settings) -> Option<Self> {
        let shrub = &p.host["shrub"];
        let heads = &shrub["heads"];
        let length = heads["cm"].as_f64()? * PER_CENTIMETRE;
        if wand(p) {
            return None;
        }
        let number = |v: &Value, default: f64| v.as_f64().unwrap_or(default);
        let layout = shrub_bloom(p);
        let form = heads["form"].as_str().unwrap_or("");
        let lone = is_lone(p, layout, form);

        // One unit is the length of most models before a layout scales them.
        let unit = number(&shrub["height"], 1.) * number(&shrub["leafSize"], 1.) * 0.1;
        let along = heads["along"].is_number();
        let half_width = number(&heads["w"], half_width(form));
        let (span, girth) = if lone {
            (lone_span(p, layout, form), 1.)
        } else if layout == 3 {
            // Berries that grow few together have longer stalks.
            let few = number(&shrub["berries"], 1.) < 4.;
            let stalk = if few { 1.04 } else { 0.676 };
            (stalk * if form == "bead" { 0.75 } else { 1.7 }, 1.)
        } else if bell_spike(p) {
            (2.9, (half_width * 2.9 / 0.65).min(1.))
        } else {
            head_span(layout, form, half_width)
        };
        let size = length / (unit * span);

        // Flowers of the whole shrub, and the shoots that they share.
        let mut total = number(&heads["count"], 60.) * number(&heads["each"], 1.);
        let sites = if along { 5. } else { 3. };
        let shoots = number(&shrub["branches"], 1.) * number(&shrub["forks"], 6.);
        let open = shoots * sites * OUTER_SHARE;
        if lone && let Some(flower) = flower(p).filter(|flower| flower.truss != Truss::Single) {
            total /= f64::from(flower.count);
        }
        let berries = layout == 3;
        let most = match (lone, along) {
            _ if berries => 1,
            (true, true) => 14,
            (true, false) => 5,
            (false, true) => 6,
            (false, false) => 1,
        };
        let flowers = (total / (0.8 * open)).ceil().clamp(1., f64::from(most)) as u32;
        let nodes = if berries {
            number(&shrub["nodes"], 1.)
        } else {
            1.
        };
        Some(Self {
            scale: if berries { 1. } else { size },
            fruit: size,
            girth,
            odds: total / (open * f64::from(flowers) * nodes),
            flowers: if lone {
                flowers * models(layout)
            } else {
                flowers
            },
            lone,
            along,
            even: heads["even"] == true,
            layout,
        })
    }

    /// The number of models in one head, for a layout that usually has `usual`. Narrow spikes
    /// have smaller flowers, and need more of them.
    pub fn fill(&self, usual: u32) -> u32 {
        if !matches!(self.layout, 1 | 5 | 6 | 7 | 15 | 16) || self.girth >= 1. {
            return usual;
        }
        // A bell has two crossed pictures and a stalk.
        let each = if self.layout == 1 { 3 } else { 1 };
        let flowers = f64::from(usual / each) / self.girth;
        (flowers.round() as u32).min(FULLEST.max(usual / each)) * each
    }

    /// The words of `Wood` in `flora_form.wesl` that hold the measurements. The first is zero
    /// for shrubs without any.
    pub fn words(measured: Option<&Self>) -> [u32; 3] {
        measured.map_or([0; 3], |m| {
            let heads = if m.lone { 1 } else { m.flowers };
            [
                (m.odds as f32).to_bits(),
                (m.girth as f32).to_bits(),
                u32::from(m.lone) | u32::from(m.along) << 1 | u32::from(m.even) << 2 | heads << 8,
            ]
        })
    }
}

// Whether the shrub's measurements are those of single flowers, or of whole spikes that a
// single model shows.
fn is_lone(p: &Settings, layout: u32, form: &str) -> bool {
    match layout {
        _ if blossom(p) == Some(Blossom::WattleSpikes) => true,
        // Berries have a layout of their own, and so do daisies on stalks.
        3 | 10 | 14 | 21 => false,
        24 => true,
        _ => matches!(form, "face" | "tube") || (layout == 12 && form == "spike"),
    }
}

// Models that a layout needs for each flower. Those of trumpets cross.
fn models(layout: u32) -> u32 {
    if layout == 2 { 2 } else { 1 }
}

// Half the usual width of a head as a share of its length.
fn half_width(form: &str) -> f64 {
    match form {
        "spike" => 0.17,
        "tube" => 0.24,
        "panicle" => 0.36,
        _ => 0.5,
    }
}

// Units that one flower measures: its length for tubes, or its width.
fn lone_span(p: &Settings, layout: u32, form: &str) -> f64 {
    let model = match layout {
        2 => 1.6,
        5 => 1.84 * 1.24,
        6 => 1.32 * 1.24,
        8 => 0.98,
        9 => 1.01,
        11 => 1.56 * 1.42,
        1 | 13 => 0.8,
        _ => 1.24,
    };
    let Some(flower) = flower(p) else {
        return 0.9 * model;
    };
    let mouth = 2. * flower.size * (flower.breadth + flower.tip);
    let width = match flower.form {
        Form::Tube if form == "tube" => flower.size.max(mouth),
        Form::Tube => mouth,
        Form::Open | Form::Daisy => 2. * flower.size * flower.lean.min(1.2).cos().max(0.5),
        Form::Pea => 1.5 * flower.size,
        _ => flower.size,
    };
    f64::from(width) * model
}

// Units that a whole head measures, and how much to narrow or widen it so that half its width
// is `half` of its length.
fn head_span(layout: u32, form: &str, half: f64) -> (f64, f64) {
    // Heads along a stem: the length of the stem with its last flowers, how far flowers reach
    // from it, and the layout's own scale.
    let (stem, reach, scale) = match layout {
        // Bells in a row, balls and domes.
        1 => return (2.2, 1.),
        4 if form == "brush" => return (1.4, 1.),
        4 => return (2.24, 1.),
        8 => return (3.9, 1.),
        9 => return (3.6, 1.),
        13 => return (1.9, 1.),
        17 => return (3.1, 1.),
        5 => (2.4, 1.1, 1.84),
        6 => (2.4, 1.1, 1.32),
        7 => (3.6, 0.98, 1.),
        15 => (3.5, 0.68, 1.),
        16 => (2.3, 0.68, 1.),
        // Daisies on a stalk.
        14 => return (1.5, 1.),
        10 | 21 => return (4.2, 1.),
        _ => return (3.9, 1.),
    };
    // Domes and whorls are measured across.
    let (length, half) = match form {
        "patch" if layout == 16 => (3.45, 0.145),
        "puff" => (3.45, 0.145),
        "patch" => (1.5, 0.33),
        _ => (1., half),
    };
    (stem * scale / length, (half * stem / reach).max(SLIMMEST))
}
