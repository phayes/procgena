//! A sprig is a small piece of a plant's crown shaped from triangles, such as a twig with
//! its leaves, a small branch with needles, or a flower. A plant repeats the same sprigs
//! in many places throughout its crown.
use crate::{FloraOptions, Recipe, card_leaf_colours, leaf_donor, profile};
use serde_json::Value;

/// Value of `detail` that selects sprigs.
pub(crate) const DETAIL: &str = "sprigs";

/// Returns whether the species supports `detail: sprigs`. Pass the exact species name,
/// such as `English Oak`. Use [`FloraOptions::validate`] to check the other settings.
#[must_use]
pub fn has_sprigs(species: &str) -> bool {
    profile(species).is_some_and(|p| suits(species, p))
}

/// As [`has_sprigs`], for the profile of `species`.
pub(crate) fn suits(species: &str, profile: &Value) -> bool {
    // Each leaf of these trees has hundreds of small leaflets, too many for the whole
    // tree to fit in memory.
    let vast = matches!(
        species,
        "Royal Poinciana" | "Guanacaste" | "African Locust Bean"
    );
    // With sprigs this low mat grows wider or narrower by a seventh of its height.
    let resized = species == "Bearberry";
    let woody = profile["plantKind"] == "tree" || profile["plantKind"] == "shrub";
    woody && !vast && !resized
}

/// Returns whether the recipe's settings are compatible with sprigs, or it doesn't use
/// them.
#[must_use]
pub fn fit(recipe: &Recipe) -> bool {
    validate(recipe).is_ok()
}

impl Recipe {
    /// Returns whether this recipe requests sprigs, even if the settings are incompatible.
    #[must_use]
    pub fn uses_sprigs(&self) -> bool {
        self.detail == DETAIL
    }

    /// Returns the recipe with leaf cards, which are flat surfaces with a cutout image, in
    /// place of sprigs. Other recipes are unchanged.
    #[must_use]
    pub fn with_cards(mut self) -> Self {
        if self.uses_sprigs() {
            self.detail = "balanced".into();
        }
        self
    }
}

impl FloraOptions {
    /// Returns a copy with `detail` set to `balanced` if the recipe requests sprigs.
    /// This puts the leaves in the same mesh as the branches. Each leaf is a flat
    /// surface with a cutout image. Other recipes are unchanged.
    #[must_use]
    pub fn without_sprigs(&self) -> Self {
        let mut options = self.clone();
        options.recipe = options.recipe.with_cards();
        options
    }
}

/// Reports the first setting incompatible with sprigs. Other recipes pass this check.
pub(crate) fn validate(p: &Recipe) -> Result<(), String> {
    if !p.uses_sprigs() {
        return Ok(());
    }
    let unsupported = |setting: &str| {
        Err(format!(
            "Sprigs can't be grown with this recipe.{setting}. Set recipe.detail to balanced."
        ))
    };

    // Sprigs model the plant's own leaves, not those of another species. They can stand
    // in for the maple card on a maple.
    let Some(profile) = profile(&p.species).filter(|_| has_sprigs(&p.species)) else {
        return unsupported("species");
    };
    if leaf_donor(p) != p.species || profile["settings"]["shape"] != *p.shape {
        return unsupported("leafSource");
    }
    let card = p.uses_card();
    if card && (p.leaf_card != p.shape || card_leaf_colours(&p.leaf_card).is_none()) {
        return unsupported("leafCard");
    }

    // The ground flattens the crown of an uprooted plant, but sprigs keep their shape.
    if p.habit == "uprooted" {
        return unsupported("habit");
    }

    // Only leaves with a central vein can have these notches cut into them.
    let notch = if p.basal_notch != 0. {
        Some("basalNotch")
    } else if p.split_tip != 0. {
        Some("splitTip")
    } else if p.leaf_form == "bilobed" {
        Some("leafForm")
    } else {
        None
    };
    let own = &profile["foliage"];
    let parted = matches!(
        p.shape.as_str(),
        "oak" | "maple" | "star" | "compound" | "palmate" | "pleated"
    ) || p.pinnae.is_some_and(|n| n > 0.)
        || p.leaf_lobes.is_some_and(|n| n > 0.)
        || matches!(p.leaf_form.as_str(), "cordate" | "lobed")
        || ["pinnae", "fingers", "lobes"]
            .iter()
            .any(|key| own[key].as_f64().is_some_and(|n| n > 0.));
    match notch {
        Some(setting) if parted => unsupported(setting),
        _ => Ok(()),
    }
}
