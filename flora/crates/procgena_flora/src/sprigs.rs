//! A sprig is a small piece of a plant's crown shaped from triangles, such as a twig with
//! its leaves, a small branch with needles, or a flower. A plant repeats the same sprigs
//! in many places throughout its crown.
use crate::{FloraOptions, Recipe, card_leaf_colours, leaf_donor, profile};

/// Value of `detail` that selects sprigs.
pub(crate) const DETAIL: &str = "sprigs";

/// Returns whether the species supports `detail: sprigs`. Pass the exact species name,
/// such as `English Oak`. Use [`FloraOptions::validate`] to check the other settings.
#[must_use]
pub fn has_sprigs(species: &str) -> bool {
    matches!(
        species,
        "English Oak"
            | "Quaking Aspen"
            | "Apple Tree"
            | "Bigleaf Maple"
            | "White Ash"
            | "Flowering Dogwood"
            | "Common Hazel"
            | "Salal"
            | "Red Huckleberry"
            | "Pussy Willow"
            | "Scots Pine"
            | "Eastern White Pine"
            | "Douglas Fir"
            | "Western Redcedar"
    )
}

impl Recipe {
    /// Returns whether this recipe requests sprigs, even if the settings are incompatible.
    #[must_use]
    pub fn uses_sprigs(&self) -> bool {
        self.detail == DETAIL
    }
}

impl FloraOptions {
    /// Returns a copy with `detail` set to `balanced` if the recipe requests sprigs.
    /// This puts the leaves in the same mesh as the branches. Each leaf is a flat
    /// surface with a cutout image. Other recipes are unchanged.
    #[must_use]
    pub fn without_sprigs(&self) -> Self {
        let mut options = self.clone();
        if options.recipe.uses_sprigs() {
            options.recipe.detail = "balanced".into();
        }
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

    // The oak is the only one whose number of lobes can change.
    if p.shape != "oak" && p.leaf_lobes.is_some_and(|n| n > 0.) {
        return unsupported("leafLobes");
    }

    // These settings paint a different leaf from the ones that sprigs model.
    if matches!(p.leaf_form.as_str(), "cordate" | "bilobed") {
        return unsupported("leafForm");
    }
    if p.pinnae.is_some_and(|n| n > 0.) {
        return unsupported("pinnae");
    }
    if p.basal_notch != 0. {
        return unsupported("basalNotch");
    }
    if p.split_tip != 0. {
        return unsupported("splitTip");
    }

    // Sprigs cannot show added flowers or fruit, or follow growth patterns that
    // change the shape of individual shoots. A forked twig in place of a card can
    // stand on any shoot.
    if !matches!(p.organ.as_str(), "native" | "none") {
        return unsupported("organ");
    }
    if p.branching == "continuation" && !card {
        return unsupported("branching");
    }
    if !matches!(p.habit.as_str(), "natural" | "sapling" | "old") {
        return unsupported("habit");
    }
    Ok(())
}
