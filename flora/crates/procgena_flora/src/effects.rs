//! Which growth settings change a plant.
use crate::{Recipe, StemCount, grown_stems, most_stems, profile, stem_count};
use serde_json::Value;

/// Whether a different value of a growth setting could change the plant of `recipe`, given its
/// species and its other settings. `setting` is the name of the setting in a saved recipe, such
/// as `stemAngle`. The result is true for a setting that has nothing to do with growth.
///
/// Use this to leave out controls that would do nothing.
pub fn has_effect(recipe: &Recipe, setting: &str) -> bool {
    match profile(&recipe.species) {
        Some(info) if info["plantKind"] == "tree" => tree_effect(recipe, info, setting),
        _ => true,
    }
}

fn tree_effect(recipe: &Recipe, info: &Value, setting: &str) -> bool {
    // The form, the spacing and the angle need more than one stem.
    let counted = stem_count(&recipe.species) == StemCount::Recipe;
    let several = |recipe: &Recipe| counted && grown_stems(recipe) > 1;
    let as_trunks = || Recipe {
        stem_form: "trunks".into(),
        ..recipe.clone()
    };
    match setting {
        "stems" => counted && most_stems(recipe) > 1,
        "stemForm" => info["choices"]["stemForm"].is_array() && several(&as_trunks()),
        "stemSpacing" => several(recipe),
        "stemAngle" => recipe.stem_form != "slender" && several(recipe),
        _ => true,
    }
}
