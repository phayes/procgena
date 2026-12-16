//! TreeGen vegetation controls. The production generator lives in procgena_gpu.
//! The independent reference surfaces here serve queries and conformance tests.
//! See flora/LICENSE-TreeGen for the upstream notice.
mod bark;
mod fern;
mod geometry;
mod grow;
mod import;
mod lod;
mod mips;
pub use mips::foliage_mips;
mod noise;
mod presets;
mod recipe;
mod rng;
mod wind;

use procgena_core::{ContentHasher, GeneratorKind, OptionsHash, PoolId, SpecimenId};
use serde::{Deserialize, Serialize};

pub use geometry::{Blade, Plan, Surface};
pub use grow::{Settings, growth_settings};
pub use import::{Import, import_treegen, import_treegen_base};
pub use presets::FloraPreset;
pub use recipe::Recipe;

pub const FLORA_META: &str = include_str!("flora.meta.yml");
pub const PROFILE: &str = "treegen_2_17_2";

/// The saved choice of highest detail for one preset.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameLevel {
    #[default]
    Full,
    Game,
    Mobile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FloraOptions {
    pub profile: String,
    pub default_seed: u32,
    pub game_level: GameLevel,
    #[serde(
        serialize_with = "import::serialize_recipe",
        deserialize_with = "import::deserialize_recipe"
    )]
    pub recipe: Recipe,
}

impl Default for FloraOptions {
    fn default() -> Self {
        // An empty recipe prevents the defaults of one species leaking into
        // another when the preset registry overlays a sparse YAML document.
        Self {
            profile: PROFILE.into(),
            default_seed: 0,
            game_level: GameLevel::Full,
            recipe: Recipe::default(),
        }
    }
}

/// Map a full variant seed exactly once when supplying the generator.
pub fn slot_seed(seed: u32) -> u32 {
    ((u64::from(seed) * 1_000_000) >> 32) as u32
}

impl FloraOptions {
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
        match (self.game_level, lower) {
            (level, false) => level,
            (GameLevel::Full, true) => GameLevel::Game,
            (_, true) => GameLevel::Mobile,
        }
    }

    pub fn pool_id(&self) -> PoolId {
        let mut hash = ContentHasher::new();
        hash.write_str(&self.profile);
        hash.write_u32(1); // slot seed reduction version
        import::hash(&self.recipe, &mut hash);
        PoolId::new(
            GeneratorKind::from_key("flora.generator.kind"),
            OptionsHash(hash.finish()),
        )
    }

    pub fn specimen_id(&self, seed: u32, slot: u32) -> SpecimenId {
        SpecimenId::new(seed, self.pool_id(), slot)
    }

    /// Independent CPU reference for checking the compute pipeline.
    pub fn plan(&self, lower: bool) -> Result<Plan, String> {
        let mut p = self.validated_recipe()?;
        let level = self.level(lower);
        if level != GameLevel::Full {
            p.detail = "balanced".into();
        }
        let is_fern = !p.planes.is_empty();
        let mut plan = if is_fern {
            fern::grow(&p, self.recipe.detail == "closeup")
        } else {
            grow::grow(&p)
        };
        plan.identify();
        if !is_fern || p.detail != "closeup" {
            wind::leaf_wind(&mut plan, &p);
        }
        if is_fern {
            if level == GameLevel::Mobile {
                plan.leaves = plan.leaves.min(2);
                let surface = &mut plan.foliage;
                surface.idx.truncate(12);
                surface.pos.truncate(8);
                surface.nor.truncate(8);
                surface.tint.truncate(8);
                surface.uv.truncate(8);
                surface.instance.truncate(8);
                surface.wind.truncate(8);
            }
            return Ok(plan);
        }
        Ok(match level {
            GameLevel::Full => plan,
            GameLevel::Game => lod::reduce(&p, &plan, 0.12),
            GameLevel::Mobile => lod::reduce(&p, &plan, 0.028),
        })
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
