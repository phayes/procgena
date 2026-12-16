//! Named surface recipes. Pixel generation lives in procgena_gpu.
use procgena_flora::{FloraOptions, FloraRecipe};
use serde::{Deserialize, Serialize};
mod recipes;
pub use recipes::TextureRecipe;
pub const TEXTURE_META: &str = include_str!("texture.meta.yml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    Bark,
    Scaly,
    Rock,
    End,
    Cap,
    Stem,
    Snow,
    Moss,
    Litter,
    Soil,
    Metal,
    Ice,
    Marble,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextureOptions {
    pub pattern: Pattern,
    pub default_seed: u32,
    pub resolution: u32,
    /// Unit sRGB.
    pub color: [f32; 3],
    pub roughness: f32,
    pub relief: f32,
    pub scale: f32,
    pub weathering: f32,
}
impl Default for TextureOptions {
    fn default() -> Self {
        Self {
            pattern: Pattern::Bark,
            default_seed: 334,
            resolution: 512,
            color: [0.4, 0.31, 0.24],
            roughness: 0.72,
            relief: 1.,
            scale: 1.,
            weathering: 0.2,
        }
    }
}

impl TextureOptions {
    pub fn validate(&self) -> Result<(), String> {
        if !self.resolution.is_power_of_two() || !(128..=4096).contains(&self.resolution) {
            return Err("Texture resolution must be a power of two from 128 to 4096".into());
        }
        if !self
            .color
            .into_iter()
            .chain([self.roughness, self.weathering])
            .all(|x| (0.0..=1.).contains(&x))
            || !(0.0..=2.).contains(&self.relief)
            || !(0.25..=4.).contains(&self.scale)
        {
            return Err("Invalid texture colour, roughness, relief, scale or weathering".into());
        }
        Ok(())
    }
    /// Freeze resolved settings when a project reference leaves the registry.
    pub fn reference(&self) -> String {
        format!(
            "texture:{}",
            serde_json::to_string(self).expect("texture settings")
        )
    }
    pub fn from_reference(key: &str) -> Result<Self, String> {
        let options: Self = if let Some(json) = key.strip_prefix("texture:") {
            serde_json::from_str(json).map_err(|e| e.to_string())?
        } else {
            TextureRecipe::named(
                &key.strip_prefix("builtin:")
                    .unwrap_or(key)
                    .to_ascii_lowercase(),
            )
            .ok_or_else(|| format!("Unknown texture {key}"))?
            .texture
            .clone()
        };
        options.validate()?;
        Ok(options)
    }
    /// Base atlas layout and colours for the shared TreeGen paint passes.
    pub fn paint_settings(&self) -> FloraOptions {
        let mut o = FloraRecipe::tg_english_oak().flora.clone();
        o.default_seed = self.default_seed;
        let r = &mut o.recipe;
        r.resolution = self.resolution;
        r.bark_resolution = self.resolution;
        let [red, green, blue] = self.color.map(|c| (255. * c).round() as u8);
        r.bark = format!("#{red:02x}{green:02x}{blue:02x}");
        r.leaf = r.bark.clone();
        r.tips = r.leaf.clone();
        r.roughness = self.roughness.into();
        r.leaf_roughness = r.roughness;
        r.groove_scale = self.scale.into();
        r.vein_width = r.groove_scale;
        r.ridges = self.relief.into();
        r.veins = r.ridges * 0.5;
        r.weathering = self.weathering.into();
        r.spots = r.weathering;
        r.bark_type = if self.pattern == Pattern::Scaly {
            "scaly"
        } else {
            "furrowed"
        }
        .into();
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_surface_sets_have_recipes() {
        for manifest in [
            include_str!("../../../../tree/textures.yml"),
            include_str!("../../../../deadwood/textures.yml"),
            include_str!("../../../../clump/textures.yml"),
            include_str!("../../../../terrain/textures.yml"),
            include_str!("../../../../stone/textures.yml"),
            include_str!("../../../../mushroom/textures.yml"),
        ] {
            let list = procgena_core::texture::TextureList::from_yaml(manifest).unwrap();
            for set in list.sets() {
                TextureOptions::from_reference(&set.id).unwrap();
            }
        }
    }

    #[test]
    fn catalogue_and_overrides() {
        procgena_core::meta::KindMeta::parse(TEXTURE_META).unwrap();
        assert_eq!(TextureRecipe::all().count(), 69);
        assert_eq!(
            TextureOptions::from_reference("Bark001").unwrap().pattern,
            Pattern::Bark
        );
        assert_eq!(
            TextureOptions::from_reference("TreeEnd003")
                .unwrap()
                .pattern,
            Pattern::End
        );
        for key in ["pine", "ash", "maple", "bare_twig_1"] {
            assert!(TextureOptions::from_reference(key).is_err());
        }
        let mut o = TextureOptions::from_reference("builtin:rock_01").unwrap();
        o.resolution = 256;
        o.color = [0.9, 0.25, 0.05];
        let saved = TextureOptions::from_reference(&o.reference()).unwrap();
        assert_eq!(saved.paint_settings().recipe.bark, "#e6400d");
        assert_eq!(saved.resolution, 256);
        assert!(TextureOptions::from_reference("texture:{\"resolution\":1000}").is_err());
        assert!(TextureOptions::from_reference("missing").is_err());
    }
}
