//! Leaves that grow in the same arrangement everywhere on a plant: a compound leaf, a tuft or
//! a leafy twig. Each picture of the plant's leaves shows a whole one, and so does each model.
use procgena_flora::{Recipe, leaf_donor, profile, srgb};
use serde_json::Value;

/// How the leaves of one spray are arranged, from the names in the species' profiles. The
/// order is that of the constants in `flora_leaf_spray.wesl`.
const FORMS: [&str; 5] = ["single", "pinnate", "tuft", "twig", "palmate"];

/// The number of words that describe a spray to the shaders.
pub(super) const WORDS: usize = 28;

// The spray in the profile of a recipe's leaves.
fn spray(r: &Recipe) -> Option<&'static Value> {
    let form = matches!(r.leaf_form.as_str(), "" | "native");
    let spray = &profile(leaf_donor(r))?["foliage"]["leafSpray"];
    (form && spray.is_object()).then_some(spray)
}

/// The number of leaves in each spray of a recipe, or `None` if its leaves grow one by one.
pub(crate) fn sprayed_leaves(r: &Recipe) -> Option<u32> {
    let spray = spray(r)?;
    let number = |key: &str| spray[key].as_u64().unwrap_or(0) as u32;
    Some(match spray["form"].as_str() {
        Some("single") => 1,
        Some("pinnate") => 2 * number("pairs") + 1,
        _ => number("count"),
    })
}

/// The words that describe the spray to the shaders, in the order of `LeafSpray` in
/// `flora_leaf_spray.wesl`, or zeros for a plant without sprays.
pub(super) fn words(r: &Recipe) -> [u32; WORDS] {
    let Some(spray) = spray(r) else {
        return [0; WORDS];
    };
    let form = FORMS.iter().position(|&form| spray["form"] == form);
    let mut words = [0; WORDS];
    words[0] = form.map_or(0, |i| i as u32 + 1);
    words[1] = sprayed_leaves(r).unwrap_or(0);

    let numbers = [
        ("width", 0.4),
        ("first", 0.),
        ("last", 0.),
        ("hub", 0.),
        ("length", 0.98),
        ("half", 0.1),
        ("angle", 0.),
        ("belly", 1.),
        ("round", 0.75),
        ("stalk", 0.08),
        ("ribs", 9.),
        ("teeth", 0.),
        ("tooth", 0.1),
        ("wave", 0.),
        ("waves", 4.),
        ("veins", 1.),
        ("midrib", 1.),
        ("twigEnd", 0.7),
        ("twigWidth", 0.008),
        ("whorl", 0.),
        ("curl", 0.1),
        ("fold", 0.16),
        ("arch", 0.07),
    ];
    for (word, (key, default)) in words[2..].iter_mut().zip(numbers) {
        *word = (spray[key].as_f64().unwrap_or(default) as f32).to_bits();
    }
    // Negative for a green twig.
    let twig = spray["twig"].as_str().map_or([-1.; 3], srgb);
    words[WORDS - 3..].copy_from_slice(&twig.map(|v| (v as f32).to_bits()));
    words
}
