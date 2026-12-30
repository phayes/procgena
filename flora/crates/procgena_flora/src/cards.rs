//! Authored foliage cards. The first four are colour-only ez-tree cards.
//! The remaining 22 are branch and twig sprays with matching normal maps.
//! See tree/textures.yml for sources and attribution.
use crate::{Recipe, donor_keys, profile, srgb};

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

/// The leaves that a card shows.
struct Leaves {
    /// The species with leaves of the same shape.
    species: &'static str,
    /// Colours of the darker and the paler leaves in daylight, as CSS hex strings. Many of the
    /// photographs are darker than that.
    colours: [&'static str; 2],
}

/// The leaves in a card's picture, or `None` if it shows a bare twig or isn't a card.
fn leaves(card: &str) -> Option<Leaves> {
    let (species, dark, pale) = match card {
        "ash" => ("Golden Ash", "#4a6e2e", "#7a9c57"),
        "aspen" => ("Quaking Aspen", "#ae8334", "#dcad49"),
        "oak" => ("English Oak", "#4d662c", "#7f9e4c"),
        "pine" => ("Norway Spruce", "#42551a", "#768e3e"),
        "aspen_autumn" => ("Quaking Aspen", "#a8830f", "#e0bb32"),
        "european_aspen" => ("European Aspen", "#4c6222", "#83964a"),
        "bigtooth_aspen" => ("Bigtooth Aspen", "#33411b", "#66783a"),
        "alder_buckthorn" => ("Black Tupelo", "#8a4c12", "#c68a32"),
        "smoke_bush" => ("American Persimmon", "#53202c", "#a8666a"),
        "field_maple_autumn" => ("Field Maple", "#6b3f12", "#b0803a"),
        "bamboo" => ("White Willow", "#2c4a16", "#5d8030"),
        "fir" => ("Balsam Fir", "#24341c", "#4d6440"),
        "white_pine" => ("Eastern White Pine", "#31462f", "#66806a"),
        "arborvitae_autumn" => ("Northern White Cedar", "#6b3518", "#a8703c"),
        "birch_autumn" => ("Silver Birch", "#a8761e", "#dab53c"),
        "larch" => ("European Larch", "#597a30", "#94ab55"),
        "black_locust" => ("Black Locust", "#4c5e1e", "#7a9038"),
        "olive" => ("Mediterranean Olive", "#3c5230", "#7d8f6c"),
        "cotoneaster" => ("Common Box", "#2f3d1a", "#5f7038"),
        "white_oak_autumn" => ("White Oak", "#7c2c1a", "#d0702c"),
        "white_oak" => ("White Oak", "#4a5a1c", "#7d8f3a"),
        "white_oak_dead" => ("White Oak", "#4e3a26", "#8f7454"),
        "cedar" => ("Northern White Cedar", "#4f7a30", "#8bad54"),
        "maple" => ("Field Maple", "#5c8a37", "#95be59"),
        _ => return None,
    };
    Some(Leaves {
        species,
        colours: [dark, pale],
    })
}

// `card` as `tint` colours it: their product in linear light.
fn tinted(card: &str, tint: &str) -> String {
    let linear = |v: f64| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let encoded = |v: f64| {
        if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        }
    };
    let (card, tint) = (srgb(card), srgb(tint));
    let mixed = [0, 1, 2].map(|i| encoded(linear(card[i]) * linear(tint[i])));
    let [r, g, b] = mixed.map(|v| (255. * v).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Recipe {
    pub fn uses_card(&self) -> bool {
        authored_card(&self.leaf_card)
    }

    /// Returns a recipe that uses sprigs and an authored leaf card with modelled leaves in place
    /// of the card: those of a species with the same leaves as the picture, in its colours. The
    /// recipe's `leaf` and `tips` tint them, as they tint the picture. `leaf_size` and `density`
    /// are those of the leaves, as on a tree without a card. A card of a bare twig leaves the
    /// tree without leaves. Other recipes are unchanged.
    #[must_use]
    pub fn with_modelled_card(&self) -> Self {
        let mut recipe = self.clone();
        if !self.uses_sprigs() || !self.uses_card() {
            return recipe;
        }
        recipe.leaf_card = "native".into();
        let Some(leaves) = leaves(&self.leaf_card) else {
            recipe.density = 0.;
            return recipe;
        };

        // Take the shape of the leaves from the species that has them.
        let donor = &profile(leaves.species).expect("a species in the catalogue")["settings"];
        let mut settings = serde_json::to_value(&recipe).expect("a recipe is plain data");
        for key in donor_keys("leafSource") {
            settings[key] = donor[key].clone();
        }
        settings["shape"] = donor["shape"].clone();
        settings["leafSource"] = leaves.species.into();
        let [dark, pale] = leaves.colours;
        settings["leaf"] = tinted(dark, &self.leaf).into();
        settings["tips"] = tinted(pale, &self.tips).into();
        let mut modelled: Self =
            serde_json::from_value(settings).expect("the settings of another species are valid");
        modelled.season = recipe.season;
        modelled
    }
}
