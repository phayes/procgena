//! A sprig is a twig with its leaves shaped from triangles. A tree repeats the same
//! sprig in many places throughout its crown.
use crate::{FloraOptions, Recipe, leaf_donor};

/// Value of `detail` that selects sprigs.
pub(crate) const DETAIL: &str = "sprigs";

/// Returns whether the species supports `detail: sprigs`. Pass the exact species name,
/// such as `English Oak`. Use [`FloraOptions::validate`] to check the other settings.
#[must_use]
pub fn has_sprigs(species: &str) -> bool {
    species == "English Oak"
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

    // Sprigs require English Oak leaves with their original outline and no custom leaf card.
    if !has_sprigs(&p.species) {
        return unsupported("species");
    }
    if leaf_donor(p) != "English Oak" || p.shape != "oak" {
        return unsupported("leafSource");
    }
    if p.uses_card() {
        return unsupported("leafCard");
    }

    // These settings paint a different leaf from the lobed one that sprigs model.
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
    // change the shape of individual shoots.
    if !matches!(p.organ.as_str(), "native" | "none") {
        return unsupported("organ");
    }
    if p.branching == "continuation" {
        return unsupported("branching");
    }
    if !matches!(p.habit.as_str(), "natural" | "sapling" | "old") {
        return unsupported("habit");
    }
    Ok(())
}
