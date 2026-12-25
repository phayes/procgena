//! Authored foliage cards. The first four are colour-only ez-tree cards.
//! The remaining 22 are branch and twig sprays with matching normal maps.
//! See tree/textures.yml for sources and attribution.

pub const LEAF_KINDS: [&str; 26] = [
    "ash",
    "aspen",
    "oak",
    "pine",
    "aspen_autumn",
    "european_aspen",
    "bigtooth_aspen",
    "alder_buckthorn",
    "smoke_bush",
    "field_maple_autumn",
    "bamboo",
    "fir",
    "white_pine",
    "arborvitae_autumn",
    "birch_autumn",
    "larch",
    "black_locust",
    "olive",
    "cotoneaster",
    "bare_twig_1",
    "bare_twig_2",
    "white_oak_autumn",
    "white_oak",
    "white_oak_dead",
    "cedar",
    "maple",
];

/// Only names from the published card library may become asset paths.
pub fn authored_card(name: &str) -> bool {
    LEAF_KINDS.contains(&name)
}

pub fn leaf_has_normal_map(name: &str) -> bool {
    LEAF_KINDS[4..].contains(&name)
}

/// The average colours of the darker and the paler leaves in a card's picture, as CSS
/// hex strings. `None` for cards that sprigs can't replace.
///
/// Multiply them by the recipe's `leaf` and `tips`, which tint the picture, to get the
/// colours that the plant shows.
#[must_use]
pub fn card_leaf_colours(name: &str) -> Option<[&'static str; 2]> {
    (name == "maple").then_some(["#6c9a41", "#95be59"])
}

impl crate::Recipe {
    pub fn uses_card(&self) -> bool {
        authored_card(&self.leaf_card)
    }
}
