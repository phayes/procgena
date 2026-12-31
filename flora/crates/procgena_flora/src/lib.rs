//! TreeGen vegetation controls. The production generator lives in procgena_gpu.
//! See flora/LICENSE-TreeGen for the upstream notice.
mod cards;
pub use cards::{LEAF_KINDS, authored_card, leaf_has_normal_map};
mod effects;
mod import;
pub mod plan;
mod recipe;
mod recipes;
mod season;
mod settings;
mod sprigs;
mod stems;
pub mod vine;

use procgena_core::{
    ContentHasher, DEFAULT_BASE_SEED, GeneratorKind, OptionsHash, PoolId, SpecimenId,
};
use serde::{Deserialize, Serialize};

pub use effects::has_effect;
pub use import::{
    Import, choices, donor_keys, grows_canes, import_treegen, import_treegen_base, is_integer,
    profile, species,
};
pub use recipe::Recipe;
pub use recipes::FloraRecipe;
pub use season::{
    Habit, Organs, Season, Stage, Winter, calendar_species, has_calendar, has_dead_stems,
    seasonal_organs,
};
pub use settings::{Settings, growth_settings, leaf_donor};
pub use sprigs::has_sprigs;
pub use stems::{
    StemCount, arm_count, arm_slots, grown_stems, grows_own_stems, most_stems, stem_count,
};

pub const FLORA_META: &str = include_str!("flora.meta.yml");
/// Source credits for bundled recipes and exported flora.
pub const NOTICE: &str = concat!(
    include_str!("../../../NOTICE-TreeGen.md"),
    "\n",
    include_str!("../../../LICENSE-TreeGen")
);
pub const PROFILE: &str = "treegen_2_31_0";

/// The saved choice of highest detail for one recipe.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameLevel {
    #[default]
    Full,
    Game,
    Mobile,
}

impl GameLevel {
    /// This level, or the level below it when `lower` is set. Nothing is below
    /// `Mobile`.
    #[must_use]
    pub const fn lowered(self, lower: bool) -> Self {
        match (self, lower) {
            (level, false) => level,
            (Self::Full, true) => Self::Game,
            (_, true) => Self::Mobile,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FloraOptions {
    pub profile: String,
    /// The seed this plant grows from, below one million. It sets the trunk,
    /// the branches, and which twig grows where.
    pub default_seed: u32,
    /// The project's base seed. The models of the plant's twigs, leaves and
    /// flowers come from it, so all plants of a recipe with one base seed
    /// share them. A project sets it for all of its plants, so recipe files
    /// can't hold it: these settings are written without it, and read back
    /// with [`DEFAULT_BASE_SEED`]. It isn't part of
    /// [`pool_id`](Self::pool_id).
    #[serde(skip)]
    pub base_seed: u32,
    pub game_level: GameLevel,
    /// Named texture recipe. An empty value uses the species bark controls.
    pub bark_texture: String,
    #[serde(
        serialize_with = "import::serialize_recipe",
        deserialize_with = "import::deserialize_recipe"
    )]
    pub recipe: Recipe,
}

impl Default for FloraOptions {
    fn default() -> Self {
        // An empty recipe prevents the defaults of one species leaking into
        // another when the recipe library overlays a sparse YAML document.
        Self {
            profile: PROFILE.into(),
            default_seed: 0,
            base_seed: DEFAULT_BASE_SEED,
            game_level: GameLevel::Full,
            bark_texture: String::new(),
            recipe: Recipe::default(),
        }
    }
}

/// Map a full variant seed exactly once when supplying the generator.
pub fn slot_seed(seed: u32) -> u32 {
    ((u64::from(seed) * 1_000_000) >> 32) as u32
}

impl FloraOptions {
    /// The names of the procedural textures painted for this plant: the
    /// bark texture [`bark_texture`](Self::bark_texture) names, when set.
    /// An empty `bark_texture` paints the species' own bark from the
    /// recipe instead, which names no texture. Pass them to the texture
    /// fingerprint of anything that keeps the plant's painted pixels, such
    /// as an impostor.
    #[must_use]
    pub fn texture_names(&self) -> Vec<&str> {
        if self.bark_texture.is_empty() {
            Vec::new()
        } else {
            vec![self.bark_texture.as_str()]
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.profile != PROFILE {
            return Err(format!("Unknown flora profile {}", self.profile));
        }
        if self.default_seed > 999999 {
            return Err("flora.default_seed must be in 0..=999999".into());
        }
        import::validate(&self.recipe)
    }

    pub fn validated_recipe(&self) -> Result<Recipe, String> {
        self.validate()?;
        let mut recipe = self.recipe.clone();
        recipe.seed = self.default_seed;
        Ok(recipe)
    }

    pub fn level(&self, lower: bool) -> GameLevel {
        self.game_level.lowered(lower)
    }

    pub fn pool_id(&self) -> PoolId {
        let mut hash = ContentHasher::new();
        hash.write_str(&self.profile);
        hash.write_str(&self.bark_texture);
        hash.write_u32(1); // slot seed reduction version
        import::hash(&self.recipe, &mut hash);
        PoolId::new(
            GeneratorKind::from_key("flora.generator.kind"),
            OptionsHash(hash.finish()),
        )
    }

    /// Specimen `slot` of this pool for base seed `base_seed`. Build it with
    /// [`grown_as`](Self::grown_as).
    pub fn specimen_id(&self, base_seed: u32, slot: u32) -> SpecimenId {
        SpecimenId::new(base_seed, self.pool_id(), slot)
    }

    /// These settings with the seeds of the specimen `id`, one of
    /// [`specimen_id`](Self::specimen_id)'s.
    #[must_use]
    pub fn grown_as(&self, id: SpecimenId) -> Self {
        Self {
            default_seed: slot_seed(id.seed()),
            base_seed: id.base_seed,
            ..self.clone()
        }
    }
}

/// RGBA8 readback for export and independent checks. Albedo is sRGB.
pub struct Maps {
    pub size: u32,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
    pub mips: Vec<Vec<u8>>,
}

/// Convert a validated TreeGen hex colour to encoded sRGB.
pub fn srgb(hex: &str) -> [f64; 3] {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or_default();
    [16, 8, 0].map(|shift| ((rgb >> shift) & 255u32) as f64 / 255.)
}
