//! Resolve TreeGen's specimen, height and donor controls before GPU growth.
//! See flora/LICENSE-TreeGen. The two seeded streams stay on the device.
use crate::{Recipe, profile};
use glam::DVec3;
use serde_json::Value;
use std::ops::Deref;

fn linear(s: &str) -> DVec3 {
    let rgb = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or_default();
    let channel = |shift: u32| {
        let v = ((rgb >> shift) & 255) as f64 / 255.;
        if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    DVec3::new(channel(16), channel(8), channel(0))
}

pub fn growth_settings(recipe: &Recipe) -> Settings {
    Settings::new(recipe)
}

/// Inputs for woody generation after species, habit and height adjustments.
/// Host architecture and foliage donor are independent in TreeGen.
pub struct Settings {
    pub recipe: Recipe,
    pub host: &'static Value,
    pub foliage: &'static Value,
    pub shoot: &'static Value,
    pub bush: bool,
    pub fir: bool,
    pub palm: bool,
    pub close: bool,
    pub narrow: bool,
    pub shoots: usize,
    pub lateral: f64,
    pub spacing: f64,
    pub buds: f64,
    pub shoot_length: f64,
    pub blade_length: f64,
    pub young: DVec3,
    pub leaf_colour: DVec3,
    pub tip_colour: DVec3,
}

impl Deref for Settings {
    type Target = Recipe;
    fn deref(&self) -> &Recipe {
        &self.recipe
    }
}

impl Settings {
    /// TreeGen traces a ridged collar over the ground only on ordinary trees.
    /// Palms, mangroves and other specialized roots keep their limb geometry.
    pub fn supports_surface_roots(species: &str, habit: &str) -> bool {
        habit != "uprooted"
            && !matches!(
                species,
                "Traveller’s Tree"
                    | "Cabbage Tree"
                    | "Mountain Cabbage Tree"
                    | "Joshua Tree"
                    | "Dragon's Blood Tree"
                    | "Quiver Tree"
                    | "Rhizophora racemosa"
                    | "Bald Cypress"
            )
            && ![" Palm", " Tree Fern", " Mangrove"]
                .iter()
                .any(|suffix| species.ends_with(suffix))
            && profile(species).is_some_and(|host| {
                host["plantKind"] == "tree"
                    && !matches!(
                        host["settings"]["shape"].as_str(),
                        Some("frond" | "pleated")
                    )
            })
    }

    pub fn grounded(&self) -> bool {
        Self::supports_surface_roots(&self.species, &self.habit)
    }

    pub(crate) fn new(recipe: &Recipe) -> Self {
        let mut p = recipe.clone();
        let name = p.species.as_str();
        let host = profile(name).unwrap_or(&Value::Null);
        let bush = host["shrub"].is_object();
        let palm = host["frond"].is_object()
            || matches!(
                host["settings"]["shape"].as_str(),
                Some("pleated" | "frond" | "paddle")
            )
            || name == "Quindío Wax Palm";
        let fir = host["crown"]["spire"] == true
            || matches!(
                name,
                "Mexican Weeping Pine"
                    | "Siberian Fir"
                    | "Blue Spruce"
                    | "Norway Spruce"
                    | "Black Spruce"
                    | "Douglas Fir"
            );
        let shoots = match name {
            "Giant Sequoia" | "Dawn Redwood" => 6,
            "Monterey Cypress" => 9,
            "Tamarack" | "European Larch" | "Japanese Larch" => 4,
            _ if fir => 4,
            "Weeping Willow" | "Ghaf Tree" => 5,
            _ if host["crown"]["curtain"].is_number() => 5,
            "English Oak" | "Northern Red Oak" => 9,
            _ => 6,
        };
        let shoots = if p.shoots > 0 && name != "Monterey Cypress" {
            p.shoots as usize
        } else {
            shoots
        };
        let height = host["settings"]["height"].as_f64().unwrap_or(1.);
        let ratio = if p.height_mode == "natural" {
            p.height / height
        } else {
            1.
        };
        let lateral = ratio
            .powf(if palm {
                -0.82
            } else if bush {
                -0.25
            } else {
                -0.49
            })
            .min(1.65);
        let capacity = (3600. / (p.branches * p.forks * shoots) as f64).clamp(1., 3.4);
        let spacing = if palm {
            (ratio * lateral).clamp(0.5, 1.6)
        } else {
            ratio.powf(0.78).clamp(0.18, 1.8).min(capacity.sqrt())
        };
        let buds = if palm {
            0.
        } else {
            (capacity / spacing - 1.)
                .min(ratio.powf(0.6) - 1.)
                .clamp(0., 1.)
        };
        match p.habit.as_str() {
            "winter" => p.density = 0.,
            "dead" => {
                p.density = 0.;
                p.forks = p.forks.saturating_sub(3).max(3);
                p.bend *= 1.29;
                p.twist *= 1.33;
            }
            "charred" => {
                p.density = 0.;
                p.forks = 3;
                p.radius *= 0.91;
            }
            "lightning" => {
                p.density *= 0.55;
                p.lean -= 0.065;
            }
            "storm" => {
                p.lean += 0.19;
                p.droop += 0.21;
                p.density *= 0.62;
            }
            "snow" => p.droop += 0.13,
            "moss" => p.flare *= 1.17,
            "pollarded" => {
                p.start = 0.58;
                p.branches = ((p.branches as f64 * 0.48).round() as usize).max(5);
            }
            "uprooted" => {
                p.density *= 0.59;
                p.flare *= 1.4;
            }
            "pruned" => {
                p.start = p.start.max(0.43);
                p.spread *= 0.8;
                p.irregularity *= 0.19;
                p.twist *= 0.75;
                p.density *= 1.21;
            }
            "sapling" => {
                p.height *= 0.63;
                p.radius *= 0.38;
                p.bend *= 0.48;
                p.spread *= 0.68;
                p.flare *= 0.4;
                p.lift = (p.lift + 0.16).min(1.);
                p.branches = ((p.branches as f64 * 0.58).round() as usize).max(5);
                p.forks = p.forks.saturating_sub(2).max(3);
                p.leaf_size *= 1.15;
            }
            "old" => {
                p.radius *= 1.43;
                p.spread *= 1.14;
                p.bend *= 1.36;
                p.twist *= 1.22;
                p.flare *= 1.35;
                p.density *= 0.78;
                p.irregularity = p.irregularity.max(0.82);
            }
            "windswept" => {
                if name == "Monterey Cypress" {
                    p.coastal_exposure = (1.18 * p.coastal_exposure).min(1.);
                } else {
                    p.lean += 0.23;
                }
                p.lift *= 0.68;
                p.irregularity *= 1.3;
            }
            _ => {}
        }
        if bush {
            match p.variant.as_str() {
                "compact" => {
                    p.height *= 0.79;
                    p.spread *= 0.7;
                }
                "spreading" => {
                    p.height *= 0.84;
                    p.spread *= 1.26;
                }
                _ => {}
            }
            p.leaf_size *= match name {
                "Bigleaf Hydrangea" => 1.85,
                "King Protea" => 1.42,
                _ => 1.,
            };
        }
        if p.vigour != 1. {
            p.height *= p.vigour;
            p.radius *= p.vigour;
            p.leaf_size /= p.vigour.sqrt();
        }
        p.leaf_high = p.leaf_high.max(p.leaf_low);
        if p.habit == "uprooted" {
            p.cut_height = 0.;
        }
        p.cut_height = p.cut_height.min(p.height);
        if palm && (p.shape == "frond" || host["frond"].is_object() || name == "Quindío Wax Palm")
        {
            p.density *= spacing;
        }
        if !bush && p.stems > 0 {
            // Every stem needs a branch with leaves.
            p.stems = p.stems.min(crate::stems::stem_limit(&p, host, palm));
            // Pollarding leaves only the first of several slender stems.
            if p.habit == "pollarded" && p.stem_form == "slender" && !crate::grows_own_stems(name) {
                p.stems = 1;
            }
            // Stems stand further apart as they thicken.
            if recipe.radius > 0. {
                p.stem_spacing *= p.radius / recipe.radius;
            }
        }
        let donor = profile(leaf_donor(&p)).unwrap_or(host);
        let foliage = &donor["foliage"];
        let shoot = ["spruce", "pine", "branchlet"]
            .iter()
            .find_map(|key| foliage.get(*key))
            .unwrap_or(&Value::Null);
        let shoot_length =
            (0.14 * p.height).min(p.leaf_size * shoot["scale"].as_f64().unwrap_or(1.));
        let gum = foliage["adultLength"].as_f64().map(|length| {
            length * p.leaf_size / host["settings"]["leafSize"].as_f64().unwrap_or(1.)
        });
        let narrow = p.spread < 0.2;
        p.spread *= lateral;
        p.leaf_size *= (1. / ratio).min(if palm { 2.5 } else { 5. });
        let blade_length = gum.unwrap_or(p.leaf_size * p.height / 10.)
            * foliage["lengthScale"].as_f64().unwrap_or(1.)
            * match name {
                "Mānuka" => 2.6,
                "Common Heather" | "Rosemary" | "Aak" => 2.25,
                _ if bush => 1.56,
                _ => 1.,
            }
            * if fir || p.shape == "pine" { 1.36 } else { 1. };
        let blade_length = if p.uses_card() {
            recipe.leaf_size
        } else {
            blade_length
        };
        let young = (linear(&p.young_bark) / linear(&p.bark).max(DVec3::splat(0.025)))
            .min(DVec3::splat(5.));
        Self {
            host,
            foliage,
            shoot,
            palm,
            bush,
            fir,
            close: p.detail == "closeup",
            shoots,
            lateral,
            spacing,
            buds,
            narrow,
            shoot_length,
            blade_length,
            young,
            leaf_colour: linear(&p.leaf),
            tip_colour: linear(&p.tips),
            recipe: p,
        }
    }
    pub fn donor(&self) -> &str {
        leaf_donor(&self.recipe)
    }
    pub fn conifer(&self) -> bool {
        self.shoot.is_object()
    }
    pub fn native_fir(&self) -> bool {
        self.conifer() && self.donor() == self.species
    }
    pub fn width(&self) -> f64 {
        if self.uses_card() {
            return self.leaf_width.unwrap_or(0.5);
        }
        let juvenile = self.foliage["juvenile"] == true;
        let age = self.leaf_age
            * if juvenile && self.habit == "sapling" {
                0.15
            } else {
                1.
            };
        self.leaf_width
            .or_else(|| self.foliage["width"].as_f64())
            .map_or_else(
                || match self.shape.as_str() {
                    "lance" => 0.153,
                    "maple" => 0.54,
                    "frond" => 0.045,
                    "compound" | "silk" => 0.41,
                    "bloom" | "tulip" | "seagrape" => 0.51,
                    "oak" => 0.345,
                    "needle" | "round" => 0.42,
                    "pine" => 0.4,
                    "oval" => 0.33,
                    "fan" | "palmate" => 0.59,
                    "sword" => 0.078,
                    "flame" => 0.49,
                    "redbud" => 0.48,
                    "raceme" => 0.52,
                    "pleated" => 0.76,
                    "star" => 0.55,
                    "magnolia" | "apple" => 0.36,
                    "floss" => 0.6,
                    "fern" => 0.14,
                    "wattle" => 0.16,
                    "firebush" => 0.29,
                    "succulent" => 0.129,
                    "citrus" => 0.28,
                    "paddle" => 0.179,
                    "rhododendron" => 0.19,
                    "brush" => 0.24,
                    _ => 0.35,
                },
                |width| width * (1. - (1. - age) * if juvenile { 0.68 } else { 0.24 }),
            )
    }
}

/// A hand-picked blade shape without a named donor uses its family profile.
pub fn leaf_donor(p: &Recipe) -> &str {
    if !matches!(p.leaf_source.as_str(), "" | "native") {
        return &p.leaf_source;
    }
    if profile(&p.species).is_some_and(|v| v["settings"]["shape"] == p.shape) {
        return &p.species;
    }
    match p.shape.as_str() {
        "oak" => "English Oak",
        "maple" => "Japanese Maple",
        "oval" => "American Elm",
        "pine" => "Scots Pine",
        "needle" => "Norway Spruce",
        "lance" => "Tasmanian Blue Gum",
        "compound" => "Black Walnut",
        "scale" => "Hinoki Cypress",
        "palmate" => "Horse Chestnut",
        "pleated" => "Bismarck Palm",
        "fern" => "Silver Tree Fern",
        "round" => "Quaking Aspen",
        "star" => "Sweetgum",
        "fan" => "Ginkgo",
        "frond" => "Coconut Palm",
        "bloom" => "Cherry Bloom",
        "sword" => "Dragon's Blood Tree",
        "flame" => "Royal Poinciana",
        "redbud" => "Eastern Redbud",
        "magnolia" => "Southern Magnolia",
        "floss" => "Silk Floss Tree",
        "raceme" => "Golden Chain Tree",
        "brush" => "Pōhutukawa",
        "silk" => "Persian Silk Tree",
        "tulip" => "American Tulip Tree",
        "wattle" => "Golden Wattle",
        "firebush" => "Chilean Firebush",
        "succulent" => "Quiver Tree",
        "paddle" => "Traveller’s Tree",
        "seagrape" => "Sea Grape",
        "rhododendron" => "Himalayan Rhododendron",
        "apple" => "Apple Tree",
        "citrus" => "Sweet Orange",
        _ => &p.species,
    }
}
