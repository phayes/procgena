//! A sprig is a small piece of a plant's crown shaped from triangles, such as a twig with
//! its leaves, a small branch with needles, or a flower. A plant repeats the same sprigs
//! in many places throughout its crown.
use crate::{FloraOptions, Recipe, profile};
use serde_json::Value;

/// Value of `detail` that selects sprigs.
pub(crate) const DETAIL: &str = "sprigs";

/// Returns whether the species supports `detail: sprigs`. Pass the exact species name,
/// such as `English Oak`.
#[must_use]
pub fn has_sprigs(species: &str) -> bool {
    profile(species).is_some_and(suits)
}

/// As [`has_sprigs`], for a species' profile.
pub(crate) fn suits(profile: &Value) -> bool {
    profile["plantKind"] == "tree" || profile["plantKind"] == "shrub"
}

impl Recipe {
    /// Returns whether this recipe requests sprigs, even if the species has none.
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

/// Reports a recipe that asks for sprigs of a species that has none, such as a fern.
pub(crate) fn validate(p: &Recipe) -> Result<(), String> {
    if !p.uses_sprigs() || has_sprigs(&p.species) {
        return Ok(());
    }
    Err(format!(
        "{} can't be grown with recipe.detail sprigs. Set it to closeup.",
        p.species
    ))
}
