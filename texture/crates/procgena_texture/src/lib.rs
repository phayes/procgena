//! Named surface recipes. Pixel generation lives in procgena_gpu.
use procgena_core::library::{Layer, Library};
use procgena_flora::FloraOptions;
use serde::{Deserialize, Serialize};
mod recipes;
pub use recipes::TextureRecipe;
pub const TEXTURE_META: &str = include_str!("texture.meta.yml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
// These discriminants are part of the GPU paint buffer. Zero is reserved
// for imported TreeGen materials, whose parameters come from the plant.
#[repr(u32)]
pub enum Pattern {
    Bark = 1,
    Rock = 2,
    End = 3,
    Cap = 4,
    Stem = 5,
    Snow = 6,
    Moss = 7,
    Litter = 8,
    Soil = 9,
    Metal = 10,
    Facets = 11,
    Marble = 12,
    Granite = 13,
    Clasts = 14,
    Iron = 15,
    Strata = 16,
    Ore = 17,
    Scaly = 18,
    Fibrous = 19,
    FineGrain = 20,
    Banded = 21,
    Patchy = 22,
    Smooth = 23,
    Lenticel = 24,
    Reticulate = 25,
    Block = 26,
    Horizontal = 27,
    Flaky = 28,
    Encrusted = 29,
    Aggregate = 30,
    Outcrop = 31,
    Breccia = 32,
    WeatheredMarble = 33,
    Jointed = 34,
    VeinedOre = 35,
    Glacial = 36,
    Crystals = 37,
    NeedleLitter = 38,
    Grained = 39,
    Striated = 40,
    Spalled = 41,
    Pumice = 42,
    Cliff = 43,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextureOptions {
    pub pattern: Pattern,
    pub default_seed: u32,
    pub resolution: u32,
    /// Unit sRGB.
    pub color: [f32; 3],
    /// Secondary material and bright inclusions, both encoded sRGB.
    pub accent: [f32; 3],
    pub highlight: [f32; 3],
    pub contrast: f32,
    pub grain: f32,
    pub coverage: f32,
    pub cracks: f32,
    pub lichen: f32,
    pub scars: f32,
    pub roughness: f32,
    pub roughness_variation: f32,
    pub occlusion_strength: f32,
    pub occlusion_bias: f32,
    /// Input elevation mapped to mid-grey in the packed height channel.
    pub height_center: f32,
    pub height_contrast: f32,
    pub relief: f32,
    pub scale: f32,
    /// Vertical stretch of bark sheets, lichen beds and rock fractures. One preserves the base aspect.
    pub aspect: f32,
    pub weathering: f32,
}
impl Default for TextureOptions {
    fn default() -> Self {
        Self {
            pattern: Pattern::Bark,
            default_seed: 334,
            resolution: 512,
            color: [0.4, 0.31, 0.24],
            accent: [0.28, 0.21, 0.16],
            highlight: [0.76, 0.71, 0.58],
            contrast: 1.0,
            grain: 0.5,
            coverage: 0.5,
            cracks: 0.5,
            lichen: 0.0,
            scars: 0.1,
            roughness: 0.72,
            roughness_variation: 1.,
            occlusion_strength: 1.,
            occlusion_bias: 0.,
            height_center: 0.5,
            height_contrast: 1.,
            relief: 1.,
            scale: 1.,
            aspect: 1.,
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
            .chain(self.accent)
            .chain(self.highlight)
            .chain([
                self.roughness,
                self.height_center,
                self.weathering,
                self.grain,
                self.coverage,
                self.cracks,
                self.lichen,
                self.scars,
            ])
            .all(|x| (0.0..=1.).contains(&x))
            || !(0.0..=2.).contains(&self.contrast)
            || !(0.0..=8.).contains(&self.roughness_variation)
            || !(0.0..=8.).contains(&self.occlusion_strength)
            || !(-1.0..=1.).contains(&self.occlusion_bias)
            || !(0.0..=64.).contains(&self.height_contrast)
            || !(0.0..=2.).contains(&self.relief)
            || !(0.25..=4.).contains(&self.scale)
            || !(0.25..=4.).contains(&self.aspect)
        {
            return Err("Invalid surface colour or pattern control".into());
        }
        Ok(())
    }
    /// Freeze resolved settings when a project reference leaves the library.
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
    /// The texture that `name` names in `library`: a project texture, a
    /// built-in one (`builtin:` in front names only those), or settings
    /// frozen by [`reference`](Self::reference). A bare key finds the
    /// project's texture first. `name` is looked up exactly as written.
    ///
    /// # Errors
    ///
    /// Fails when `library` has no [`TextureRecipe`] kind registered, when
    /// no texture has that name, and when the settings are invalid.
    pub fn find(library: &Library, name: &str) -> Result<Self, String> {
        if name.starts_with("texture:") {
            return Self::from_reference(name);
        }
        let options = library
            .resolve_from::<TextureRecipe>(name, Layer::Project)
            .map_err(|e| e.to_string())?
            .texture
            .clone();
        options.validate()?;
        Ok(options)
    }

    /// Base atlas layout and colours for the shared TreeGen paint passes:
    /// the English Oak species defaults at the game level, with this
    /// texture's seed, resolution, colour and bark controls.
    pub fn paint_settings(&self) -> FloraOptions {
        let mut o: FloraOptions = serde_json::from_value(serde_json::json!({
            "default_seed": self.default_seed,
            "game_level": "game",
            "recipe": {"species": "English Oak"},
        }))
        .expect("the English Oak species profile");
        let r = &mut o.recipe;
        r.resolution = self.resolution;
        r.bark_resolution = self.resolution;
        let [red, green, blue] = self.color.map(|c| (255. * c).round() as u8);
        r.bark = format!("#{red:02x}{green:02x}{blue:02x}");
        r.roughness = self.roughness.into();
        r.groove_scale = self.scale.into();
        r.groove_depth = (2.0 * self.cracks).into();
        r.ridges = self.relief.into();
        r.lichen = self.lichen.into();
        r.weathering = self.weathering.into();
        r.scars = self.scars.into();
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
                let recipe = TextureRecipe::for_source(&set.id)
                    .unwrap_or_else(|| panic!("Missing recipe for {}", set.id));
                TextureOptions::from_reference(&recipe.key).unwrap();
            }
        }
    }

    #[test]
    fn surface_names_and_files_match_the_catalogue() {
        let mut names = std::collections::HashSet::new();
        for recipe in TextureRecipe::all() {
            assert!(
                names.insert(&recipe.name),
                "Duplicate title {}",
                recipe.name
            );
            let key = recipe.name.to_ascii_lowercase().replace([' ', '-'], "_");
            assert_eq!(recipe.key, key);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes");
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            let Some(key) = path
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .strip_suffix(".texture.yml")
            else {
                continue;
            };
            let entry = TextureRecipe::named(key).unwrap_or_else(|| panic!("Unregistered {key}"));
            let text = std::fs::read_to_string(&path).unwrap();
            let file = TextureRecipe::from_yaml(key, &text).unwrap();
            assert_eq!(file.name, entry.name, "{key}");
            assert_eq!(file.texture, entry.texture, "{key}");
        }
    }

    #[test]
    fn source_ids_are_distinct_from_recipe_keys() {
        for (source, key, title) in [
            ("Bark001", "silver_furrowed_bark", "Silver Furrowed Bark"),
            ("rock_face_03", "jointed_ochre_cliff", "Jointed Ochre Cliff"),
            ("marble_rock_01", "weathered_marble", "Weathered Marble"),
        ] {
            let recipe = TextureRecipe::for_source(source).unwrap();
            assert_eq!(recipe.key, key);
            assert_eq!(recipe.name, title);
            assert!(TextureOptions::from_reference(source).is_err());
        }
    }

    #[test]
    fn find_looks_in_the_project_first() {
        let mut library = Library::new();
        assert!(TextureOptions::find(&library, "silver_furrowed_bark").is_err());
        library.register::<TextureRecipe>();
        let builtin = TextureRecipe::silver_furrowed_bark().texture.clone();
        assert_eq!(
            TextureOptions::find(&library, "silver_furrowed_bark").unwrap(),
            builtin
        );

        // A project texture with a built-in's key wins over it.
        let text = "name: Project Bark\ntexture:\n  pattern: scaly\n  default_seed: 12\n";
        library
            .add("texture", "silver_furrowed_bark", text, None)
            .unwrap();
        let project = TextureOptions::find(&library, "silver_furrowed_bark").unwrap();
        assert_eq!(project.pattern, Pattern::Scaly);
        assert_eq!(project.default_seed, 12);
        assert_eq!(
            TextureOptions::find(&library, "builtin:silver_furrowed_bark").unwrap(),
            builtin
        );

        // Frozen settings are read as they are; unknown names fail.
        let mut frozen = builtin.clone();
        frozen.resolution = 256;
        assert_eq!(
            TextureOptions::find(&library, &frozen.reference()).unwrap(),
            frozen
        );
        assert!(TextureOptions::find(&library, "missing").is_err());
        assert!(TextureOptions::find(&library, r#"texture:{"cracks":1.2}"#).is_err());
    }

    #[test]
    fn catalogue_and_overrides() {
        use procgena_core::meta::{ChoiceLists, KindMeta, SettingPath};
        let meta = KindMeta::parse(TEXTURE_META).unwrap();
        let lists = ChoiceLists::new();
        let choices = meta
            .setting(&SettingPath::parse("pattern"))
            .unwrap()
            .0
            .choices(&lists)
            .unwrap();
        for choice in choices {
            serde_json::from_value::<Pattern>(choice.value.clone()).unwrap();
        }
        for recipe in TextureRecipe::all() {
            let value = serde_json::to_value(recipe.texture.pattern).unwrap();
            assert!(
                choices.iter().any(|c| c.value == value),
                "{} is missing from Studio",
                recipe.key
            );
        }
        for (key, expected) in [
            ("arbutus_bark", Pattern::Flaky),
            ("bigleaf_maple_bark", Pattern::Reticulate),
            ("polished_marble", Pattern::Marble),
            ("clouded_ice", Pattern::Facets),
        ] {
            assert_eq!(
                TextureOptions::from_reference(key).unwrap().pattern,
                expected
            );
        }
        assert_eq!(TextureRecipe::all().count(), 73);
        assert_eq!(
            TextureOptions::from_reference("silver_furrowed_bark")
                .unwrap()
                .pattern,
            Pattern::Bark
        );
        assert_eq!(
            TextureOptions::from_reference("split_heartwood")
                .unwrap()
                .pattern,
            Pattern::End
        );
        for key in ["russet_leaf_pile", "russet_leaf_litter"] {
            let duff = TextureOptions::from_reference(key).unwrap();
            assert_eq!(duff.pattern, Pattern::Litter);
            assert_eq!(duff.default_seed, 778937);
        }
        for key in ["pine", "ash", "maple", "bare_twig_1"] {
            assert!(TextureOptions::from_reference(key).is_err());
        }
        let mut o = TextureOptions::from_reference("builtin:striated_grey_granite").unwrap();
        o.resolution = 256;
        o.color = [0.9, 0.25, 0.05];
        let saved = TextureOptions::from_reference(&o.reference()).unwrap();
        assert_eq!(saved.paint_settings().recipe.bark, "#e6400d");
        assert_eq!(saved.resolution, 256);
        for invalid in [
            r#"texture:{"contrast":-0.1}"#,
            r#"texture:{"accent":[0.2,1.2,0.0]}"#,
            r#"texture:{"cracks":1.2}"#,
            r#"texture:{"grain":-0.1}"#,
            r#"texture:{"aspect":0.0}"#,
            r#"texture:{"aspect":4.5}"#,
            r#"texture:{"coverage":1.1}"#,
            r#"texture:{"height_contrast":-0.1}"#,
            r#"texture:{"occlusion_bias":1.1}"#,
        ] {
            assert!(
                TextureOptions::from_reference(invalid).is_err(),
                "{invalid}"
            );
        }
        assert!(TextureOptions::from_reference("texture:{\"resolution\":1000}").is_err());
        assert!(TextureOptions::from_reference("missing").is_err());
    }
}
