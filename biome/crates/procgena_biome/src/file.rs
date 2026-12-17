//! Preserve authored references separately from resolved placement data.
use crate::{
    Biome, BiomeRecipe, BiomeTerrain, Ecotope, EcotopeRecipe, EcotopeRule, ecotope::file::keyed,
};
use procgena_core::{
    ChildKey,
    library::{
        Layer, Library, ReferenceSlot, References, expand_slot, link, read_link, slot_reference,
    },
    recipe::{self, Recipe, RecipeFileError, RecipeMeta},
};
use procgena_terrain::{Flags, Landform, TerrainRecipe};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

/// The Ecotope of a Biome rule, as its file gives it.
#[derive(Debug, Clone, PartialEq)]
pub enum EcotopeSource {
    /// The key of a built-in Ecotope recipe, such as `"boulder_field"`.
    Recipe(String),
    /// Ecotope settings given in full.
    Inline(Ecotope),
    /// A link (see [`link`](procgena_core::library::link)): the reference
    /// its author wrote, and the Ecotope it names. Written back as a link.
    Linked {
        /// The reference as its author wrote it.
        reference: Value,
        /// The Ecotope the reference names, with any changes applied.
        ecotope: Ecotope,
    },
}

impl Serialize for EcotopeSource {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Recipe(name) => name.serialize(s),
            Self::Inline(ecotope) => ecotope.serialize(s),
            Self::Linked { reference, ecotope } => {
                link(reference.clone(), recipe::to_value(ecotope)).serialize(s)
            }
        }
    }
}

impl<'de> Deserialize<'de> for EcotopeSource {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match read_source(Value::deserialize(d)?, "Ecotope")? {
            Source::Name(name) => Self::Recipe(name),
            Source::Inline(ecotope) => Self::Inline(ecotope),
            Source::Linked(reference, ecotope) => Self::Linked { reference, ecotope },
        })
    }
}

/// A recipe named by its key, given inline, or given by a link.
pub(crate) enum Source<T> {
    Name(String),
    Inline(T),
    Linked(Value, T),
}

/// Reads `value` as a [`Source`] of `T`, which `what` names in errors,
/// such as `"Terrain"`. A link is recognised first; a malformed link, or
/// settings that don't read as `T`, give an error naming the setting's
/// path within them.
pub(crate) fn read_source<T: serde::de::DeserializeOwned, E: serde::de::Error>(
    value: Value,
    what: &str,
) -> Result<Source<T>, E> {
    let settings = |value: Value| {
        recipe::from_value::<T>(value, "").map_err(|error| match error {
            RecipeFileError::Setting { path, message } if path == "." => E::custom(message),
            error => E::custom(error),
        })
    };
    if let Some((reference, resolved)) = read_link(&value).map_err(E::custom)? {
        if slot_reference(reference).is_none() {
            return Err(E::custom(format!(
                "Expected a {what} recipe reference in a link"
            )));
        }
        return Ok(Source::Linked(
            reference.clone(),
            settings(resolved.clone())?,
        ));
    }
    match value {
        Value::String(name) => Ok(Source::Name(name)),
        value => settings(value).map(Source::Inline),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleOptions {
    pub ecotope: EcotopeSource,
    #[serde(default)]
    pub landforms: Vec<String>,
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub excluded: Vec<String>,
    #[serde(default = "full")]
    pub weight: f32,
    #[serde(default)]
    pub blend_metres: f32,
}
fn full() -> f32 {
    1.
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BiomeOptions {
    pub default_seed: u32,
    pub terrain: BiomeTerrain,
    #[serde(with = "keyed")]
    pub ecotopes: BTreeMap<ChildKey, RuleOptions>,
}
impl Default for BiomeOptions {
    fn default() -> Self {
        Self {
            default_seed: 0,
            terrain: BiomeTerrain::Recipe("plains".into()),
            ecotopes: BTreeMap::new(),
        }
    }
}

fn flags(names: &[String]) -> Result<Flags, String> {
    let mut result = Flags::NONE;
    for name in names {
        let (flag, _) = Flags::NAMED
            .into_iter()
            .find(|(_, n)| *n == name)
            .ok_or_else(|| format!("Unknown terrain flag {name}"))?;
        if result.contains(flag) {
            return Err(format!("Duplicate terrain flag {name}"));
        }
        result |= flag;
    }
    Ok(result)
}

impl RuleOptions {
    fn resolve(&self, key: &ChildKey) -> Result<EcotopeRule, String> {
        let ecotope = match &self.ecotope {
            EcotopeSource::Recipe(name) => {
                EcotopeRecipe::named(name.strip_prefix("builtin:").unwrap_or(name))
                    .ok_or_else(|| format!("Unknown Ecotope {name}"))?
                    .ecotope
                    .clone()
            }
            EcotopeSource::Inline(e) | EcotopeSource::Linked { ecotope: e, .. } => e.clone(),
        };
        ecotope.validate()?;
        let mut landforms = Vec::new();
        for name in &self.landforms {
            let form = Landform::ALL
                .into_iter()
                .find(|l| l.name() == name)
                .ok_or_else(|| format!("Unknown landform {name}"))?;
            if landforms.contains(&form) {
                return Err(format!("Duplicate landform {name}"));
            }
            landforms.push(form);
        }
        let rule = EcotopeRule {
            key: key.clone(),
            ecotope,
            landforms,
            required: flags(&self.required)?,
            excluded: flags(&self.excluded)?,
            weight: self.weight,
            blend_metres: self.blend_metres,
        };
        rule.validate()?;
        Ok(rule)
    }
}

impl BiomeOptions {
    /// Resolve a checked terrain and a set of independently addressed Ecotopes.
    pub fn resolve(&self) -> Result<Biome, String> {
        let mut biome = Biome::empty(self.terrain.clone());
        if let BiomeTerrain::Recipe(key) = &mut biome.terrain
            && let Some(name) = key.strip_prefix("builtin:")
        {
            *key = name.to_owned().into();
        }
        TerrainRecipe::check(
            &biome
                .terrain_options(self.default_seed)
                .map_err(|e| e.to_string())?,
        )?;
        let mut salts = BTreeSet::new();
        for (key, options) in &self.ecotopes {
            if !salts.insert(key.salt()) {
                return Err(format!("Duplicate Ecotope rule salt at {key}"));
            }
            biome.ecotope_rules.push(
                options
                    .resolve(key)
                    .map_err(|e| format!("ecotopes.{key}: {e}"))?,
            );
        }
        Ok(biome)
    }
}

/// A `.biome.yml` document. Resolve its options to obtain the runtime [`Biome`].
#[derive(Debug, Clone, PartialEq)]
pub struct BiomeFile {
    pub meta: RecipeMeta,
    pub options: BiomeOptions,
}

impl Recipe for BiomeFile {
    type Options = BiomeOptions;
    const KIND: &'static str = "biome";
    fn key(&self) -> &str {
        &self.meta.key
    }
    fn name(&self) -> &str {
        &self.meta.name
    }
    fn description(&self) -> &str {
        &self.meta.description
    }
    fn group(&self) -> &str {
        &self.meta.group
    }
    fn options(&self) -> &Self::Options {
        &self.options
    }
    fn into_options(self) -> Self::Options {
        self.options
    }
    fn from_parts(meta: RecipeMeta, options: Self::Options, _: Option<&'static Self>) -> Self {
        Self { meta, options }
    }
    fn all() -> impl Iterator<Item = &'static Self> {
        static FILES: LazyLock<Vec<BiomeFile>> = LazyLock::new(|| {
            let mut files = vec![
                recipe::read("pine_glade", include_str!("../biomes/pine_glade.biome.yml"))
                    .expect("pine_glade"),
                recipe::read(
                    "rock_garden",
                    include_str!("../biomes/rock_garden.biome.yml"),
                )
                .expect("rock_garden"),
                recipe::read(
                    "tg_coastal_glade",
                    include_str!("../biomes/tg_coastal_glade.biome.yml"),
                )
                .expect("tg_coastal_glade"),
            ];
            files.extend(BiomeRecipe::BARE_LAND.into_iter().map(|p| BiomeFile {
                meta: RecipeMeta {
                    key: p.key.into_owned(),
                    name: p.name.into_owned(),
                    description: p.description.into_owned(),
                    group: p.group.into_owned(),
                    ..RecipeMeta::default()
                },
                options: BiomeOptions {
                    terrain: p.biome.terrain,
                    default_seed: p.default_seed,
                    ..Default::default()
                },
            }));
            files
        });
        FILES.iter()
    }
    fn check(options: &BiomeOptions) -> Result<(), String> {
        options.resolve().map(drop)
    }
    fn references() -> References {
        References { slots, expand }
    }
}

fn slots(v: &Value) -> Vec<ReferenceSlot> {
    let mut result = Vec::new();
    if let Some(name) = slot_reference(&v["terrain"]) {
        result.push(ReferenceSlot {
            kind: "terrain",
            path: "terrain".into(),
            reference: name.to_owned(),
        });
    }
    for (key, rule) in v["ecotopes"].as_object().into_iter().flatten() {
        if let Some(name) = slot_reference(&rule["ecotope"]) {
            result.push(ReferenceSlot {
                kind: "ecotope",
                path: format!("ecotopes.{key}.ecotope"),
                reference: name.to_owned(),
            });
        }
        for mut slot in (EcotopeRecipe::references().slots)(&rule["ecotope"]) {
            slot.path = format!("ecotopes.{key}.ecotope.{}", slot.path);
            result.push(slot);
        }
    }
    result
}

fn expand(v: &mut Value, r: &Library) -> Result<(), RecipeFileError> {
    fn needs_expansion<P: Recipe>(v: &Value, r: &Library) -> bool {
        slot_reference(v).is_some_and(|name| {
            !v.is_string() || !matches!(r.find(P::KIND, name), Ok((Layer::BuiltIn, _)))
        })
    }
    if needs_expansion::<TerrainRecipe>(&v["terrain"], r) {
        expand_slot::<TerrainRecipe>(&mut v["terrain"], r).map_err(|e| e.at("terrain"))?;
    }
    for (key, rule) in v
        .get_mut("ecotopes")
        .and_then(Value::as_object_mut)
        .into_iter()
        .flatten()
    {
        let Some(source) = rule.get_mut("ecotope") else {
            continue;
        };
        let path = format!("ecotopes.{key}.ecotope");
        if needs_expansion::<EcotopeRecipe>(source, r) {
            expand_slot::<EcotopeRecipe>(source, r).map_err(|e| e.at(&path))?;
        }
        if source.is_object() {
            (EcotopeRecipe::references().expand)(source, r).map_err(|e| e.at(&path))?;
        }
    }
    Ok(())
}
