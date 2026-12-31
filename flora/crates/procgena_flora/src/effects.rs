//! Which growth settings change a plant.
use crate::{
    Recipe, Settings, StemCount, grown_stems, grows_canes, most_stems, profile, stem_count,
};
use serde_json::Value;

/// Whether a growth setting does anything for the plant of `recipe`. It is false for a setting
/// that the species ignores, and for the form, spacing and angle of stems when there is only
/// one. `setting` is the name of the setting in a saved recipe, such as `stemAngle`. The result
/// is true for a setting that has nothing to do with growth.
///
/// A setting that waits for another one counts as doing something, as `cutAngle` does before
/// `cutHeight` is set. So does `stemForm` on a pollarded tree with one slender stem, which can
/// have more as full trunks.
///
/// The same goes for a setting that only shapes broken limbs, as `spread` can on a tree that was
/// struck by lightning, since the seed decides whether any limb breaks.
///
/// Use this to leave out controls that would do nothing.
pub fn has_effect(recipe: &Recipe, setting: &str) -> bool {
    let Some(info) = profile(&recipe.species) else {
        return true;
    };
    if setting == "surfaceRoots" {
        return Settings::supports_surface_roots(&recipe.species, &recipe.habit);
    }
    let tree = info["plantKind"] == "tree";
    if !tree && info["plantKind"] != "shrub" {
        return true;
    }
    match setting {
        "stems" | "stemForm" | "stemSpacing" | "stemAngle" if tree => {
            stem_effect(recipe, info, setting)
        }
        // Only a trunk is sawn at a slant. Those of trees that grow canes are too low, unless
        // they are pollarded.
        "cutAngle" if tree => !grows_canes(&recipe.species) || recipe.habit == "pollarded",
        // The bared roots of a fallen tree have tips, even if it has no branches.
        "tipRadius" if tree && recipe.habit == "uprooted" => true,
        // The leaves of these have an angle of their own, except for a golden bell's leaf cards.
        "droop" if recipe.species == "Kerda" => false,
        "droop" if recipe.species == "Golden Bell" => !recipe.uses_sprigs(),
        "start" | "lift" | "irregularity" if recipe.stem_form == "wand" => {
            wand_effect(recipe, info, setting)
        }
        _ => {
            let crown = Crown::of(&recipe.species, info);
            // Broken limbs have a place and a length of their own.
            let broken = matches!(
                recipe.habit.as_str(),
                "dead" | "charred" | "lightning" | "storm"
            );
            if tree && broken && crown.breaks() && matches!(setting, "start" | "spread") {
                return true;
            }
            if crown == Crown::Tuft && matches!(setting, "spread" | "lift") {
                return has_arms(recipe);
            }
            crown.goes_by(setting)
        }
    }
}

/// Whether a tree that ends in a few large heads has arms below them. The first branch of each
/// stem is its head, and only the others are arms.
fn has_arms(recipe: &Recipe) -> bool {
    // Some growth forms have more or fewer branches than the recipe.
    let grown = Settings::new(recipe);
    recipe.habit != "pollarded" && grown.branches as u32 > grown.stems
}

/// Whether the wands of a shrub go by its `start`, `lift` or `irregularity`.
fn wand_effect(recipe: &Recipe, info: &Value, setting: &str) -> bool {
    // Wands this far apart in metres each have a lean and a height of their own.
    if setting == "start" || recipe.stem_spacing >= 0.2 {
        return false;
    }
    let shrub = &info["shrub"];
    let shape = match recipe.variant.as_str() {
        "natural" | "sparse" | "compact" | "spreading" => shrub["architecture"].as_str(),
        variant => Some(variant),
    };
    if setting == "irregularity" {
        return shape != Some("hedge");
    }

    // The tops of many shrubs follow an outline that `lift` doesn't change.
    let mound = matches!(
        shrub["bloom"].as_str(),
        Some("panicle" | "flat" | "single" | "rays")
    );
    let outlined = matches!(
        recipe.species.as_str(),
        "Common Box" | "Rosemary" | "Big Sagebrush" | "Dwarf Birch"
    );
    shape.is_none() && !mound && !outlined
}

fn stem_effect(recipe: &Recipe, info: &Value, setting: &str) -> bool {
    // The form, the spacing and the angle need more than one stem.
    let counted = stem_count(&recipe.species) == StemCount::Recipe;
    let several = |recipe: &Recipe| counted && grown_stems(recipe) > 1;
    let as_trunks = || Recipe {
        stem_form: "trunks".into(),
        ..recipe.clone()
    };
    match setting {
        "stems" => counted && most_stems(recipe) > 1,
        "stemForm" => {
            // A tree that is held to one slender stem can still have several full trunks.
            let held = counted && most_stems(recipe) == 1 && most_stems(&as_trunks()) > 1;
            info["choices"]["stemForm"].is_array() && (held || several(&as_trunks()))
        }
        "stemSpacing" => several(recipe),
        _ => recipe.stem_form != "slender" && several(recipe),
    }
}

/// The ways that a tree or shrub grows its crown, as far as they ignore different settings.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Crown {
    /// Boughs that fork into leafy shoots.
    Boughs,
    /// The scaffold arms of a gum.
    Gum,
    /// Canes from the base.
    Canes,
    /// Leaves with many leaflets at the top of a stem.
    Feather,
    /// Round leaves at the top of a stem.
    Fan,
    /// Fronds whose parts have measured sizes and counts.
    TreeFern,
    /// Fronds that have more leaflets the more forks a recipe asks for.
    SilverFern,
    /// The flat fan of a traveller's tree.
    Traveller,
    /// Arms that end in heads of sword leaves, as on a joshua tree.
    Swords,
    /// A few large heads on a bare stem.
    Tuft,
    /// Forks of a dragon's blood tree, each with a rosette at its end.
    Dragon,
    /// Upright forks with a few large leaves each.
    Rosettes,
    /// Forks of a quiver tree, which split in two again and again up to a rosette each.
    Quiver,
    /// Whorls of the monkey puzzle and its kin.
    Araucaria,
    /// Wind-shaped arms of a monterey cypress.
    Monterey,
    /// A bare pole hung with leaves.
    Pole,
    /// Bare arms that fork like a candelabrum.
    Candelabrum,
    /// Steep boughs that end in upswept plumes.
    Plumes,
}

impl Crown {
    fn of(species: &str, info: &Value) -> Self {
        let crown = &info["crown"];
        let shape = info["settings"]["shape"].as_str();
        match species {
            "Traveller’s Tree" => return Self::Traveller,
            "Silver Tree Fern" => return Self::SilverFern,
            "Cabbage Tree" | "Joshua Tree" => return Self::Swords,
            "Dragon's Blood Tree" => return Self::Dragon,
            "Quiver Tree" => return Self::Quiver,
            "Monkey Puzzle" | "Norfolk Island Pine" | "Paraná Pine" => return Self::Araucaria,
            "Monterey Cypress" => return Self::Monterey,
            "Quindío Wax Palm" => return Self::Feather,
            _ => {}
        }
        match crown["draw"].as_str() {
            Some("ferox") => return Self::Pole,
            Some("neinei") => return Self::Candelabrum,
            Some("kanuka") => return Self::Plumes,
            _ => {}
        }
        if grows_canes(species) {
            Self::Canes
        } else if info["frond"]["size"].is_number() {
            Self::TreeFern
        } else if shape == Some("pleated") {
            Self::Fan
        } else if info["frond"].is_object() || matches!(shape, Some("frond" | "paddle")) {
            Self::Feather
        } else if !crown["tuft"].is_null() {
            Self::Tuft
        } else if crown["rosette"].is_number() {
            Self::Rosettes
        } else if info["scaffold"]["adultLength"].is_number() {
            Self::Gum
        } else {
            Self::Boughs
        }
    }

    /// Whether limbs of a tree with this crown break off when it is dead or damaged.
    fn breaks(self) -> bool {
        use Crown::*;
        !matches!(self, Canes | Pole | Candelabrum | Plumes)
    }

    /// Whether plants with this crown go by a growth setting while they are whole.
    fn goes_by(self, setting: &str) -> bool {
        use Crown::*;
        let ignored = match setting {
            "branches" | "tipRadius" => matches!(self, Pole),
            "forks" => matches!(self, Fan | TreeFern | Traveller | Pole | Candelabrum),
            "shoots" => !matches!(self, Boughs | Gum),
            "start" => matches!(self, Canes | TreeFern | SilverFern | Traveller | Tuft),
            "spread" => matches!(self, Pole),
            "lift" => matches!(self, Canes | Traveller | Rosettes | Pole | Candelabrum),
            "irregularity" => !matches!(self, Boughs | Dragon | Rosettes | Araucaria | Monterey),
            "crownDome" => !matches!(self, Boughs),
            "droop" => matches!(self, Canes | Pole | Candelabrum),
            _ => false,
        };
        !ignored
    }
}
