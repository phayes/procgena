//! Preserve authored references separately from resolved placement data.
use crate::{Biome, BiomeTerrain, Ecotope, EcotopeRecipe, EcotopeRule, ecotope::file::keyed};
use procgena_core::{
    ChildKey,
    library::{ReferenceSlot, References, link, read_link, slot_reference},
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
///
/// A recipe reference such as `"boulder_field"` doesn't read as one: read
/// the file through
/// [`Library::read`](procgena_core::library::Library::read) or
/// [`Library::resolve`](procgena_core::library::Library::resolve), which
/// turn its references into links.
#[derive(Debug, Clone, PartialEq)]
pub enum EcotopeSource {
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
            Self::Inline(ecotope) => ecotope.serialize(s),
            Self::Linked { reference, ecotope } => {
                link(reference.clone(), recipe::to_value(ecotope)).serialize(s)
            }
        }
    }
}

impl<'de> Deserialize<'de> for EcotopeSource {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match read_source(Value::deserialize(d)?, "ecotope")? {
            Source::Inline(ecotope) => Self::Inline(ecotope),
            Source::Linked(reference, ecotope) => Self::Linked { reference, ecotope },
        })
    }
}

/// Why a recipe reference was refused: the `kind` recipe `reference` is
/// named in settings read without a library to look it up in.
pub(crate) fn unlinked(kind: &str, reference: &str) -> String {
    format!(
        "the {kind} recipe {reference:?} can't be looked up without a library: \
         open the file through a library (Library::read or Library::resolve)"
    )
}

/// A recipe given inline, or given by a link.
pub(crate) enum Source<T> {
    Inline(T),
    Linked(Value, T),
}

/// Reads `value` as a [`Source`] of `T`, whose recipe kind is `kind`, such
/// as `"terrain"`. A link is recognised first; a recipe reference is
/// refused (see [`unlinked`]); a malformed link, or settings that don't
/// read as `T`, give an error naming the setting's path within them.
pub(crate) fn read_source<T: serde::de::DeserializeOwned, E: serde::de::Error>(
    value: Value,
    kind: &str,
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
                "Expected a {kind} recipe reference in a link"
            )));
        }
        return Ok(Source::Linked(
            reference.clone(),
            settings(resolved.clone())?,
        ));
    }
    if let Some(reference) = slot_reference(&value) {
        return Err(E::custom(unlinked(kind, reference)));
    }
    settings(value).map(Source::Inline)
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
            terrain: BiomeTerrain::recipe(
                &crate::library::builtin()
                    .resolve::<TerrainRecipe>("plains")
                    .expect("the built-in plains Terrain"),
            ),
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
        TerrainRecipe::check(&biome.terrain_options(self.default_seed))?;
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
///
/// A Biome that names a Terrain or an Ecotope recipe, including one that
/// leaves out its Terrain and so takes the plains recipe's, can only be
/// read through a library: read files with
/// [`Library::read`](procgena_core::library::Library::read) or
/// [`Library::resolve`](procgena_core::library::Library::resolve).
/// Reading one with [`procgena_core::recipe::read`] refuses each recipe
/// reference.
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
            // The embedded files, with the recipes they name looked up
            // among the built-in recipes.
            let read = |key: &str, text: &str| {
                crate::library::builtin()
                    .read::<BiomeFile>(key, text)
                    .unwrap_or_else(|error| {
                        panic!("built-in recipe {key} is not a valid Biome file: {error}")
                    })
            };
            let mut files = vec![
                read(
                    "pine_glade",
                    include_str!("../../../../assets/recipes/biome/pine_glade.biome.yml"),
                ),
                read(
                    "rock_garden",
                    include_str!("../../../../assets/recipes/biome/rock_garden.biome.yml"),
                ),
                read(
                    "tg_coastal_glade",
                    include_str!("../../../../assets/recipes/biome/tg_coastal_glade.biome.yml"),
                ),
            ];
            files.extend(crate::recipes::bare_land().iter().map(|p| BiomeFile {
                meta: RecipeMeta {
                    key: p.key.to_string(),
                    name: p.name.to_string(),
                    description: p.description.to_string(),
                    group: p.group.to_string(),
                    ..RecipeMeta::default()
                },
                options: BiomeOptions {
                    terrain: p.biome.terrain.clone(),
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
        References { slots }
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
