//! How many stems a tree has, and which species leave that to the recipe.
use crate::{Recipe, Settings, profile};
use serde_json::{Value, json};

/// The most stems that a recipe can ask for.
pub(crate) const MOST_STEMS: u32 = 16;

/// What decides how many stems a tree has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StemCount {
    /// The recipe's `stems`.
    Recipe,
    /// The recipe's `branches`, each of which is a stem that rises from a low stub.
    Branches,
    /// The species, whose stems are part of its crown.
    Species {
        /// Whether the number also changes with the seed.
        varies: bool,
    },
}

/// What decides how many stems a tree of this species has.
pub fn stem_count(species: &str) -> StemCount {
    match species {
        "Serviceberry" | "Staghorn Sumac" => StemCount::Branches,
        "Snow Gum" | "Red Mallee" | "Dwarf Apple" => StemCount::Species { varies: true },
        "Narrow-leaved Paperbark" | "Coastal Tea Tree" => StemCount::Species { varies: false },
        _ => StemCount::Recipe,
    }
}

/// The number of stems that a tree grows. It is less than the recipe's `stems` if the tree has
/// too few branches for that, since every stem and scaffold arm needs one that keeps its leaves.
///
/// It is 1 for a pollarded tree with slender stems, except for a species that
/// [grows them in its own way](grows_own_stems), such as a birch or a palm that grows in clumps.
/// It is also 1 for a species whose [`stem_count`] is not [`StemCount::Recipe`], however many
/// stems its crown has.
pub fn grown_stems(recipe: &Recipe) -> u32 {
    Settings::new(recipe).stems
}

/// The most stems that a tree can grow with the other settings of `recipe`.
pub fn most_stems(recipe: &Recipe) -> u32 {
    let mut full = recipe.clone();
    full.stems = MOST_STEMS;
    grown_stems(&full)
}

/// How many scaffold arms grow from the trunk of a tree, apart from the random ones that
/// [`arm_slots`] makes room for. `host` is the profile of the tree's species. Pass `branches` as
/// it is after the growth habit has changed it.
pub fn arm_count(recipe: &Recipe, host: &Value) -> u32 {
    if recipe.habit == "pollarded" {
        return 0;
    }
    let form = &host["scaffold"];
    let arms = form["arms"].as_u64().unwrap_or(0) as u32;
    if form["adultLength"].is_number() {
        arms
    } else {
        arms.min((recipe.branches as u32).saturating_sub(1))
    }
}

/// The most scaffold arms that a tree can grow, over all seeds: a gum may have one more than
/// [`arm_count`], and a second leader. Takes the same arguments as `arm_count`.
pub fn arm_slots(recipe: &Recipe, host: &Value) -> u32 {
    let arms = arm_count(recipe, host);
    let form = &host["scaffold"];
    if arms > 0 && form["adultLength"].is_number() {
        (arms + 1).min((recipe.branches as u32).saturating_sub(1))
            + u32::from(form["basal"] != true && recipe.branches >= 4)
    } else {
        arms
    }
}

/// How many branches keep living leaves. Pollarded, pruned and sparse palms lose some of their
/// fronds, and the lowest ones of some fan palms are dry. A palm whose density leaves it bare
/// counts as if it had all its blades. Takes the same arguments as [`stem_limit`].
fn leafy_branches(recipe: &Recipe, host: &Value, palm: bool) -> u32 {
    let branches = recipe.branches as u32;
    if !palm {
        return branches;
    }
    let traveller = recipe.species == "Traveller’s Tree";
    let fan = host["settings"]["shape"] == "pleated";
    let density = recipe.density as f32;

    // The same rules as `keeps_frond` in `flora_basal.wesl`, in single precision like there.
    let low = match recipe.species.as_str() {
        _ if recipe.habit == "pruned" => 0.28,
        "Doum Palm" => 0.217,
        "Windmill Palm" => 0.129,
        "California Fan Palm" => 0.302,
        _ => 0.,
    };
    let keeps = |i: &u32| {
        let (place, count) = (*i as f32, branches as f32);
        let cut = recipe.habit == "pollarded" && !i.is_multiple_of(3);
        let stays = !cut && place + 0.18 >= low * count;
        let blade = if density <= 0. {
            true
        } else if traveller {
            place < (count * (density / 1.45).min(1.) + 0.5).floor()
        } else {
            !fan || (place * 0.754_877_7).fract() < density / 1.8
        };
        stays && blade
    };
    (0..branches).filter(keeps).count() as u32
}

/// The most stems that `stems` can give a tree: as many as it has leafy branches for, or 1 if
/// its species doesn't go by the setting. Pass `recipe` as it is after the growth habit has
/// changed it, the profile of its species as `host`, and whether it is a palm or a tree fern.
pub(crate) fn stem_limit(recipe: &Recipe, host: &Value, palm: bool) -> u32 {
    // A young toothed lancewood has no branches: it is a bare pole.
    let pole = host["crown"]["draw"] == "ferox";
    if pole || stem_count(&recipe.species) != StemCount::Recipe {
        return 1;
    }
    // Every scaffold arm takes a branch too. The strongest leader of a gum can take a second
    // one before its weakest gets any.
    let arms = arm_slots(recipe, host);
    let second = u32::from(arms > 0 && host["scaffold"]["adultLength"].is_number());
    let branches = leafy_branches(recipe, host, palm);
    branches.saturating_sub(arms + second).max(1)
}

/// Whether a tree has a way of its own to grow slender stems: from the foot of the first, from
/// low on it, or as the suckers of a clump.
pub fn grows_own_stems(species: &str) -> bool {
    own_stems(species, profile(species).unwrap_or(&Value::Null)).is_some()
}

// The stems of such a tree, the first included, as its species has them.
fn own_stems(species: &str, profile: &Value) -> Option<u64> {
    let leaders = matches!(
        species,
        "Grey Mangrove"
            | "Black Mangrove"
            | "Paper Birch"
            | "Himalayan Birch"
            | "River Birch"
            | "Black Alder"
            | "Açaí Palm"
            | "Mountain Birch"
            | "Andean Polylepis"
    ) || species.starts_with("Polylepis");
    let canes = profile["frond"]["canes"].as_u64();
    canes.or(leaders.then_some(3))
}

// Whether slender stems can carry the crown of a tree. The arms of a gum, and a few crowns that
// are drawn in ways of their own, only grow on full trunks.
fn takes_slender_stems(species: &str, profile: &Value) -> bool {
    let crown = &profile["crown"];
    let drawn = matches!(crown["draw"].as_str(), Some("ferox" | "neinei"));
    let arms = profile["scaffold"].is_object();
    !arms && !drawn && crown["tuft"].is_null() && species != "Doum Palm"
}

/// Gives a tree the settings for its stems, with the number, form and spacing that its species
/// has.
pub(crate) fn extend(species: &str, profile: &mut Value) {
    if stem_count(species) != StemCount::Recipe {
        profile["settings"]["stems"] = json!(1);
        profile["settings"]["stemAngle"] = json!(20);
        return;
    }
    let slender = profile["crown"]["stems"].as_u64();
    let canes = profile["frond"]["canes"].as_u64();
    let built_in = slender.or_else(|| own_stems(species, profile));
    let count = built_in.unwrap_or(1);

    // How far the outer stems stand from the first one on average, in trunk radii. Those of the
    // other species fork from one base, or low on the trunk.
    let reach = match (slender, canes) {
        (Some(_), _) => 2.9,
        (_, Some(canes)) => 1.9 + 0.4 * canes as f64,
        _ if species == "Açaí Palm" => 3.1,
        _ => 0.,
    };

    // They stand in a ring, where many are closer to each other than to the first.
    let ring = reach * profile["settings"]["radius"].as_f64().unwrap();
    let outer = (count as f64 - 1.).max(2.);
    let spacing = ring * (2. * (std::f64::consts::PI / outer).sin()).min(1.);

    let takes_slender = takes_slender_stems(species, profile);
    let settings = &mut profile["settings"];
    settings["stems"] = json!(count);
    settings["stemAngle"] = json!(20);
    settings["stemSpacing"] = json!((spacing * 1000.).round() / 1000.);
    if takes_slender {
        let form = if built_in.is_some() {
            "slender"
        } else {
            "trunks"
        };
        settings["stemForm"] = json!(form);
        profile["choices"]["stemForm"] = json!(["slender", "trunks"]);
    }
}
